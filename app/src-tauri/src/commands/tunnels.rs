//! Running port forwards.

use std::sync::Arc;
use std::sync::atomic::Ordering;

use kiitos_core::hosts::ForwardKind;
use serde::Serialize;
use tauri::State;
use ts_rs::TS;

use crate::error::{AppError, AppResult};
use crate::state::{ActiveForward, AppState};

type S<'a> = State<'a, Arc<AppState>>;

#[derive(Serialize, TS)]
#[ts(export)]
pub struct TunnelStatus {
    pub forward_id: String,
    pub started_at: i64,
    pub connections: u64,
    pub bytes_in: u64,
    pub bytes_out: u64,
}

pub async fn stop_forward(state: &AppState, forward_id: &str) {
    if let Some(f) = state.forwards.lock().await.remove(forward_id) {
        f.running.stop().await;
    }
}

/// Removes tunnels whose SSH connection has died.
pub async fn prune_dead(state: &AppState) {
    let dead: Vec<String> = state
        .forwards
        .lock()
        .await
        .values()
        .filter(|f| f.running.is_dead())
        .map(|f| f.forward_id.clone())
        .collect();
    for id in dead {
        stop_forward(state, &id).await;
    }
}

pub async fn start(state: &Arc<AppState>, forward_id: &str) -> AppResult<()> {
    prune_dead(state).await;
    if state.forwards.lock().await.contains_key(forward_id) {
        return Ok(());
    }
    let f = state.db.get_forward(forward_id).await?;
    if f.bind_address != "127.0.0.1"
        && f.bind_address != "localhost"
        && f.bind_address != "::1"
        && f.kind != ForwardKind::Remote
    {
        tracing::warn!("forward {} listens on {}", f.id, f.bind_address);
    }
    let conn = crate::connect::connection(state, &f.host_id).await?;
    let port = u16::try_from(f.bind_port).map_err(|_| AppError::coded("invalid", "port"))?;
    let target = || -> AppResult<(String, u16)> {
        Ok((
            f.target_host
                .clone()
                .ok_or_else(|| AppError::coded("invalid", "target host"))?,
            f.target_port
                .and_then(|p| u16::try_from(p).ok())
                .ok_or_else(|| AppError::coded("invalid", "target port"))?,
        ))
    };
    let running = match f.kind {
        ForwardKind::Local => {
            let (h, p) = target()?;
            kiitos_ssh::forward::start_local(conn, &f.bind_address, port, h, p).await?
        }
        ForwardKind::Remote => {
            let (h, p) = target()?;
            kiitos_ssh::forward::start_remote(conn, &f.bind_address, port, h, p).await?
        }
        ForwardKind::Dynamic => {
            kiitos_ssh::forward::start_dynamic(conn, &f.bind_address, port).await?
        }
    };
    state.forwards.lock().await.insert(
        f.id.clone(),
        ActiveForward {
            host_id: f.host_id.clone(),
            forward_id: f.id,
            running,
            started_at: kiitos_core::now_ms(),
        },
    );
    Ok(())
}

#[tauri::command]
pub async fn tunnel_start(state: S<'_>, forward_id: String) -> AppResult<()> {
    state.vault().await?;
    let st = state.inner().clone();
    start(&st, &forward_id).await
}

#[tauri::command]
pub async fn tunnel_stop(state: S<'_>, forward_id: String) -> AppResult<()> {
    state.vault().await?;
    stop_forward(&state, &forward_id).await;
    Ok(())
}

/// Starts every forward of a host marked as auto-start.
#[tauri::command]
pub async fn tunnels_autostart(state: S<'_>, host_id: String) -> AppResult<Vec<String>> {
    state.vault().await?;
    let st = state.inner().clone();
    let mut started = Vec::new();
    for f in st
        .db
        .list_forwards(Some(&host_id))
        .await?
        .into_iter()
        .filter(|f| f.auto_start)
    {
        if start(&st, &f.id).await.is_ok() {
            started.push(f.id);
        }
    }
    Ok(started)
}

#[tauri::command]
pub async fn tunnels_status(state: S<'_>) -> AppResult<Vec<TunnelStatus>> {
    state.vault().await?;
    prune_dead(&state).await;
    Ok(state
        .forwards
        .lock()
        .await
        .values()
        .map(|f| TunnelStatus {
            forward_id: f.forward_id.clone(),
            started_at: f.started_at,
            connections: f.running.stats.connections.load(Ordering::Relaxed),
            bytes_in: f.running.stats.bytes_in.load(Ordering::Relaxed),
            bytes_out: f.running.stats.bytes_out.load(Ordering::Relaxed),
        })
        .collect())
}
