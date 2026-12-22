//! SFTP browser and transfer queue. An endpoint id is `local` or a host id.

use std::sync::Arc;

use kiitos_core::sftp::{Bookmark, TransferLog};
use kiitos_sftp::endpoint::Entry;
use kiitos_sftp::queue::{AskConflict, ConflictInfo, Emit};
use kiitos_sftp::{
    ConflictPolicy, Endpoint, TransferEvent, TransferQueue, TransferRequest, TransferState,
};
use tauri::{Emitter, State};

use crate::error::{AppError, AppResult};
use crate::state::{AppState, PromptAnswer};

type S<'a> = State<'a, Arc<AppState>>;

pub const LOCAL: &str = "local";

pub(crate) fn sftp_err(e: kiitos_sftp::SftpError) -> AppError {
    AppError::coded(
        if e.code() == "cancelled" {
            "cancelled"
        } else {
            "sftp"
        },
        e.to_string(),
    )
}

/// Returns the endpoint and a label for it.
pub async fn endpoint(state: &Arc<AppState>, id: &str) -> AppResult<(Endpoint, String)> {
    if id == LOCAL {
        state.vault().await?;
        return Ok((Endpoint::Local, "local".into()));
    }
    let host = state.db.get_host(id).await?;
    // Validates the pooled connection against the current settings first.
    let conn = crate::connect::connection(state, id).await?;
    let cached = state.sftp_sessions.lock().await.get(id).cloned();
    if let Some((c, s)) = cached
        && Arc::ptr_eq(&c, &conn)
        && s.canonicalize(".").await.is_ok()
    {
        return Ok((
            Endpoint::Remote {
                label: host.name.clone(),
                session: s,
            },
            host.name,
        ));
    }
    let (conn, session) = match kiitos_sftp::open_session(&conn).await {
        Ok(s) => (conn, s),
        Err(_) => {
            crate::connect::disconnect(state, id).await;
            let conn = crate::connect::connection(state, id).await?;
            let s = kiitos_sftp::open_session(&conn).await.map_err(sftp_err)?;
            (conn, s)
        }
    };
    let session = Arc::new(session);
    state
        .sftp_sessions
        .lock()
        .await
        .insert(id.to_string(), (conn, session.clone()));
    Ok((
        Endpoint::Remote {
            label: host.name.clone(),
            session,
        },
        host.name,
    ))
}

/// The global transfer queue (created on first use).
pub async fn queue(state: &Arc<AppState>) -> Arc<TransferQueue> {
    let mut q = state.transfer_queue.lock().await;
    if let Some(q) = q.as_ref() {
        return q.clone();
    }
    let app = state.app.clone();
    let st = state.clone();
    let emit: Emit = Arc::new(move |e: TransferEvent| {
        let _ = app.emit("sftp://transfer", &e);
        if matches!(
            e.state,
            TransferState::Done | TransferState::Failed | TransferState::Cancelled
        ) {
            let st = st.clone();
            tauri::async_runtime::spawn(async move {
                let status = match e.state {
                    TransferState::Done => "done",
                    TransferState::Failed => "failed",
                    _ => "cancelled",
                };
                let now = kiitos_core::now_ms();
                let _ = st
                    .db
                    .log_transfer(
                        &e.id,
                        &e.source,
                        &e.destination,
                        i64::try_from(e.bytes_done).unwrap_or(i64::MAX),
                        status,
                        e.error.as_deref(),
                        now,
                        now,
                    )
                    .await;
            });
        }
    });
    let st = state.clone();
    let ask: AskConflict = Arc::new(move |info: ConflictInfo| {
        let st = st.clone();
        Box::pin(async move {
            let payload = serde_json::json!({ "info": info });
            match st
                .ask(
                    "sftp://conflict",
                    payload,
                    std::time::Duration::from_secs(3600),
                )
                .await
            {
                Some(PromptAnswer::Conflict { decision }) => Some(decision),
                _ => None,
            }
        })
    });
    let concurrency = usize::try_from(state.settings().await.sftp_concurrency.max(1)).unwrap_or(3);
    let created = Arc::new(TransferQueue::new(concurrency, emit, ask));
    *q = Some(created.clone());
    created
}

#[tauri::command]
pub async fn sftp_home(state: S<'_>, endpoint_id: String) -> AppResult<String> {
    state.vault().await?;
    let st = state.inner().clone();
    let (ep, _) = endpoint(&st, &endpoint_id).await?;
    ep.home().await.map_err(sftp_err)
}

#[tauri::command]
pub async fn sftp_list(state: S<'_>, endpoint_id: String, path: String) -> AppResult<Vec<Entry>> {
    state.vault().await?;
    let st = state.inner().clone();
    let (ep, _) = endpoint(&st, &endpoint_id).await?;
    ep.list(&path).await.map_err(sftp_err)
}

#[tauri::command]
pub async fn sftp_stat(
    state: S<'_>,
    endpoint_id: String,
    path: String,
) -> AppResult<Option<Entry>> {
    state.vault().await?;
    let st = state.inner().clone();
    let (ep, _) = endpoint(&st, &endpoint_id).await?;
    ep.stat(&path).await.map_err(sftp_err)
}

#[tauri::command]
pub async fn sftp_mkdir(state: S<'_>, endpoint_id: String, path: String) -> AppResult<()> {
    state.vault().await?;
    let st = state.inner().clone();
    let (ep, _) = endpoint(&st, &endpoint_id).await?;
    ep.mkdir(&path).await.map_err(sftp_err)
}

#[tauri::command]
pub async fn sftp_rename(
    state: S<'_>,
    endpoint_id: String,
    from: String,
    to: String,
) -> AppResult<()> {
    state.vault().await?;
    let st = state.inner().clone();
    let (ep, _) = endpoint(&st, &endpoint_id).await?;
    ep.rename(&from, &to).await.map_err(sftp_err)
}

#[tauri::command]
pub async fn sftp_remove(state: S<'_>, endpoint_id: String, paths: Vec<String>) -> AppResult<()> {
    state.vault().await?;
    let st = state.inner().clone();
    let (ep, _) = endpoint(&st, &endpoint_id).await?;
    for p in paths {
        ep.remove(&p).await.map_err(sftp_err)?;
    }
    Ok(())
}

#[tauri::command]
pub async fn sftp_chmod(
    state: S<'_>,
    endpoint_id: String,
    path: String,
    mode: u32,
) -> AppResult<()> {
    state.vault().await?;
    let st = state.inner().clone();
    let (ep, _) = endpoint(&st, &endpoint_id).await?;
    ep.chmod(&path, mode).await.map_err(sftp_err)
}

/// Queues transfers of `source_paths` into `dest_dir`; returns transfer ids.
#[tauri::command]
pub async fn sftp_transfer(
    state: S<'_>,
    source_id: String,
    source_paths: Vec<String>,
    dest_id: String,
    dest_dir: String,
    policy: ConflictPolicy,
) -> AppResult<Vec<String>> {
    state.vault().await?;
    let st = state.inner().clone();
    let (src, src_label) = endpoint(&st, &source_id).await?;
    let (dst, dst_label) = endpoint(&st, &dest_id).await?;
    let q = queue(&st).await;
    let mut ids = Vec::new();
    for p in source_paths {
        ids.push(
            q.enqueue(TransferRequest {
                source: src.clone(),
                source_label: src_label.clone(),
                source_path: p,
                dest: dst.clone(),
                dest_label: dst_label.clone(),
                dest_dir: dest_dir.clone(),
                policy,
                follow_symlinks: false,
            })
            .await,
        );
    }
    Ok(ids)
}

#[tauri::command]
pub async fn sftp_pause(state: S<'_>, transfer_id: String, paused: bool) -> AppResult<()> {
    state.vault().await?;
    queue(state.inner()).await.pause(&transfer_id, paused).await;
    Ok(())
}

#[tauri::command]
pub async fn sftp_pause_all(state: S<'_>, paused: bool) -> AppResult<()> {
    state.vault().await?;
    queue(state.inner()).await.pause_all(paused).await;
    Ok(())
}

#[tauri::command]
pub async fn sftp_cancel(state: S<'_>, transfer_id: String) -> AppResult<()> {
    state.vault().await?;
    queue(state.inner()).await.cancel(&transfer_id).await;
    Ok(())
}

/// Number of transfers queued or running (status bar).
#[tauri::command]
pub async fn sftp_active(state: S<'_>) -> AppResult<usize> {
    state.vault().await?;
    Ok(queue(state.inner()).await.active().await)
}

#[tauri::command]
pub async fn sftp_close(state: S<'_>, endpoint_id: String) -> AppResult<()> {
    if let Some((_, s)) = state.sftp_sessions.lock().await.remove(&endpoint_id) {
        let _ = s.close().await;
    }
    Ok(())
}

#[tauri::command]
pub async fn sftp_history(state: S<'_>, limit: Option<i64>) -> AppResult<Vec<TransferLog>> {
    state.vault().await?;
    Ok(state.db.list_transfers(limit.unwrap_or(100)).await?)
}

#[tauri::command]
pub async fn bookmarks_list(state: S<'_>, endpoint_id: String) -> AppResult<Vec<Bookmark>> {
    state.vault().await?;
    let host = (endpoint_id != LOCAL).then_some(endpoint_id.as_str());
    Ok(state.db.list_bookmarks(host).await?)
}

#[tauri::command]
pub async fn bookmark_add(
    state: S<'_>,
    endpoint_id: String,
    path: String,
    name: String,
) -> AppResult<Bookmark> {
    state.vault().await?;
    let host = (endpoint_id != LOCAL).then_some(endpoint_id.as_str());
    Ok(state.db.add_bookmark(host, &path, &name).await?)
}

#[tauri::command]
pub async fn bookmark_delete(state: S<'_>, id: String) -> AppResult<()> {
    state.vault().await?;
    Ok(state.db.delete_bookmark(&id).await?)
}
