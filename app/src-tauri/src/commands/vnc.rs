//! Remote desktops over VNC (docs/modulos/escritorios.md, ADR 0011).
//!
//! Rust connects (SSH tunnel or direct), negotiates and authenticates with
//! the VNC server, then relays bytes to noVNC over IPC: server → interface
//! through a raw `Channel`, interface → server through `vnc_send` with a
//! sequence number (reordered here). No local port is opened and the
//! password never reaches the interface.

use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;

use kiitos_core::vnc::{VncDesktop, VncDesktopInput, VncMosaic, VncMosaicInput};
use kiitos_vnc::VncError;
use serde::Serialize;
use tauri::ipc::{Channel, InvokeResponseBody};
use tauri::{Emitter, State};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio::sync::mpsc;
use tokio::task::AbortHandle;
use ts_rs::TS;
use zeroize::Zeroizing;

use crate::error::{AppError, AppResult};
use crate::state::AppState;

type S<'a> = State<'a, Arc<AppState>>;

const TIMEOUT: Duration = Duration::from_secs(10);
/// Open sessions at once (a full mosaic plus large views).
pub const MAX_SESSIONS: usize = 32;
/// Messages from the interface waiting for an earlier one: past this the
/// session is broken and closes.
const MAX_PENDING: usize = 1024;
/// Largest single message from the interface (noVNC splits long clipboard
/// text into several).
const MAX_MESSAGE: usize = 256 * 1024;
/// Messages queued towards the server: when full, `vnc_send` waits
/// (backpressure), so memory stays bounded (64 × 256 KiB at most).
const QUEUE: usize = 64;
/// Bytes sent to the interface and not yet acknowledged (`vnc_ack`): past
/// this, Rust stops reading from the server until the webview catches up,
/// so a server streaming unsolicited data cannot grow memory without bound.
const MAX_UNACKED: u64 = 8 * 1024 * 1024;

/// Server → interface flow control.
#[derive(Default)]
struct Flow {
    unacked: std::sync::atomic::AtomicU64,
    acked: tokio::sync::Notify,
}

trait Stream: AsyncRead + AsyncWrite + Unpin + Send {}
impl<T: AsyncRead + AsyncWrite + Unpin + Send> Stream for T {}

fn vnc_err(e: VncError) -> AppError {
    AppError::coded(e.code(), e.to_string())
}

/// What the interface shows of a desktop (never the password).
#[derive(Debug, Clone, Serialize, TS)]
#[ts(export)]
pub struct VncDesktopView {
    #[serde(flatten)]
    #[ts(flatten)]
    pub desktop: VncDesktop,
    pub has_password: bool,
}

impl From<VncDesktop> for VncDesktopView {
    fn from(desktop: VncDesktop) -> Self {
        Self {
            has_password: desktop.has_password(),
            desktop,
        }
    }
}

/// Sent as `vnc://closed` when a session ends.
#[derive(Debug, Clone, Serialize, TS)]
#[ts(export)]
pub struct VncClosed {
    pub session_id: String,
    /// Error code when it ended with an error (`vnc_io`…); `None` when it
    /// was closed by the interface or the server ended normally.
    pub code: Option<String>,
    pub message: Option<String>,
}

pub struct VncSession {
    tx: mpsc::Sender<(u64, Vec<u8>)>,
    flow: Arc<Flow>,
    tasks: Vec<AbortHandle>,
}

#[tauri::command]
pub async fn vnc_list(state: S<'_>) -> AppResult<Vec<VncDesktopView>> {
    state.vault().await?;
    Ok(state
        .db
        .vnc_desktops()
        .await?
        .into_iter()
        .map(Into::into)
        .collect())
}

#[tauri::command]
pub async fn vnc_save(
    state: S<'_>,
    id: Option<String>,
    input: VncDesktopInput,
) -> AppResult<VncDesktopView> {
    let vault = state.vault().await?;
    Ok(state
        .db
        .save_vnc_desktop(&vault, id.as_deref(), input)
        .await?
        .into())
}

#[tauri::command]
pub async fn vnc_delete(state: S<'_>, id: String) -> AppResult<()> {
    state.vault().await?;
    Ok(state.db.delete_vnc_desktop(&id).await?)
}

#[tauri::command]
pub async fn vnc_mosaic_list(state: S<'_>) -> AppResult<Vec<VncMosaic>> {
    state.vault().await?;
    Ok(state.db.vnc_mosaics().await?)
}

#[tauri::command]
pub async fn vnc_mosaic_save(
    state: S<'_>,
    id: Option<String>,
    input: VncMosaicInput,
) -> AppResult<VncMosaic> {
    state.vault().await?;
    Ok(state.db.save_vnc_mosaic(id.as_deref(), input).await?)
}

#[tauri::command]
pub async fn vnc_mosaic_delete(state: S<'_>, id: String) -> AppResult<()> {
    state.vault().await?;
    Ok(state.db.delete_vnc_mosaic(&id).await?)
}

/// Opens the transport to the desktop's VNC port.
async fn transport(st: &Arc<AppState>, desktop: &VncDesktop) -> AppResult<Box<dyn Stream>> {
    let port =
        u16::try_from(desktop.vnc_port).map_err(|_| AppError::coded("invalid", "invalid port"))?;
    let timeout = || AppError::coded("vnc_timeout", "no answer from the VNC port");
    if desktop.mode == "direct" {
        let tcp = tokio::time::timeout(
            TIMEOUT,
            tokio::net::TcpStream::connect((desktop.vnc_host.as_str(), port)),
        )
        .await
        .map_err(|_| timeout())?
        .map_err(|e| AppError::coded("vnc_io", e.to_string()))?;
        let _ = tcp.set_nodelay(true);
        Ok(Box::new(tcp))
    } else {
        let host = desktop
            .host_id
            .as_deref()
            .ok_or_else(|| AppError::coded("invalid", "an SSH tunnel needs a host"))?;
        let conn = crate::connect::connection(st, host).await?;
        let channel = tokio::time::timeout(TIMEOUT, conn.open_tcpip(&desktop.vnc_host, port))
            .await
            .map_err(|_| timeout())?
            .map_err(|e| AppError::coded("vnc_io", e.to_string()))?;
        Ok(Box::new(channel.into_stream()))
    }
}

/// Connects to a desktop and returns the session id. Server bytes go to
/// `on_data`; interface bytes come through `vnc_send`. The session ends
/// with `vnc://closed`.
#[tauri::command]
pub async fn vnc_open(
    state: S<'_>,
    desktop_id: String,
    on_data: Channel<InvokeResponseBody>,
) -> AppResult<String> {
    let vault = state.vault().await?;
    let st = state.inner().clone();
    if st.vnc_sessions.lock().await.len() >= MAX_SESSIONS {
        return Err(AppError::coded(
            "vnc_too_many",
            format!("at most {MAX_SESSIONS} desktops at once"),
        ));
    }
    let desktop = st.db.vnc_desktop(&desktop_id).await?;
    let password: Option<Zeroizing<Vec<u8>>> = match &desktop.password_secret_id {
        Some(sid) => Some(st.db.get_secret(&vault, sid).await?),
        None => None,
    };
    drop(vault);
    let stream = transport(&st, &desktop).await?;
    let authed = kiitos_vnc::connect(stream, password.as_deref().map(|p| p.as_slice()), TIMEOUT)
        .await
        .map_err(vnc_err)?;
    drop(password);

    // Registered under the lock, after a fresh check: a lock of the vault
    // or other opens while this one was connecting are seen here, and the
    // tasks below cannot end (and unregister) before the session exists.
    let mut sessions = st.vnc_sessions.lock().await;
    if !st.is_unlocked().await {
        return Err(AppError::Core(kiitos_core::CoreError::Locked));
    }
    if sessions.len() >= MAX_SESSIONS {
        return Err(AppError::coded(
            "vnc_too_many",
            format!("at most {MAX_SESSIONS} desktops at once"),
        ));
    }
    let session_id = kiitos_core::new_id();
    let (ui, bridge) = tokio::io::duplex(256 * 1024);
    let (mut ui_read, mut ui_write) = tokio::io::split(ui);
    let (tx, mut rx) = mpsc::channel::<(u64, Vec<u8>)>(QUEUE);

    // Bridge: handshake with noVNC, then relay to the server.
    let app = st.app.clone();
    let st_end = st.clone();
    let sid = session_id.clone();
    let bridge_task = tokio::spawn(async move {
        let result = kiitos_vnc::serve(authed, bridge, TIMEOUT).await;
        let (code, message) = match result {
            Ok(()) => (None, None),
            Err(e) => (Some(e.code().to_string()), Some(e.to_string())),
        };
        // Gone from the registry first, so no new bytes are accepted.
        if let Some(s) = st_end.vnc_sessions.lock().await.remove(&sid) {
            for t in s.tasks {
                t.abort();
            }
        }
        let _ = app.emit(
            "vnc://closed",
            VncClosed {
                session_id: sid,
                code,
                message,
            },
        );
    });

    // Server → interface. End of stream means the bridge ended (it reports
    // why). A failed send means the interface's channel is gone: then the
    // whole session closes, so no unreachable session keeps its slot.
    let st_reader = st.clone();
    let sid_reader = session_id.clone();
    let flow = Arc::new(Flow::default());
    let reader_flow = flow.clone();
    let reader_task = tokio::spawn(async move {
        use std::sync::atomic::Ordering;
        let mut buf = vec![0u8; 64 * 1024];
        loop {
            // Wait for the interface to consume what it already has.
            while reader_flow.unacked.load(Ordering::Acquire) > MAX_UNACKED {
                reader_flow.acked.notified().await;
            }
            match ui_read.read(&mut buf).await {
                Ok(0) | Err(_) => break,
                Ok(n) => {
                    reader_flow.unacked.fetch_add(n as u64, Ordering::AcqRel);
                    if on_data
                        .send(InvokeResponseBody::Raw(buf[..n].to_vec()))
                        .is_err()
                    {
                        // In its own task: closing aborts this one.
                        tokio::spawn(async move { close(&st_reader, &sid_reader).await });
                        break;
                    }
                }
            }
        }
    });

    // Interface → server, in sequence order.
    let writer_task = tokio::spawn(async move {
        let mut next = 0u64;
        let mut pending: BTreeMap<u64, Vec<u8>> = BTreeMap::new();
        while let Some((seq, data)) = rx.recv().await {
            if seq < next {
                continue;
            }
            pending.insert(seq, data);
            if pending.len() > MAX_PENDING {
                break;
            }
            while let Some(data) = pending.remove(&next) {
                if ui_write.write_all(&data).await.is_err() {
                    return;
                }
                next += 1;
            }
        }
        // Closing our half ends the bridge.
        let _ = ui_write.shutdown().await;
    });

    let session = VncSession {
        tx,
        flow,
        tasks: vec![
            reader_task.abort_handle(),
            writer_task.abort_handle(),
            bridge_task.abort_handle(),
        ],
    };
    sessions.insert(session_id.clone(), session);
    drop(sessions);
    Ok(session_id)
}

/// Bytes from noVNC for the server; `seq` starts at 0 for each session.
#[tauri::command]
pub async fn vnc_send(state: S<'_>, session_id: String, seq: u64, data: Vec<u8>) -> AppResult<()> {
    if data.len() > MAX_MESSAGE {
        // Dropping it would leave a gap in the sequence: the stream could
        // never continue, so the session ends visibly instead.
        close(&state, &session_id).await;
        return Err(AppError::coded("invalid", "message too large"));
    }
    // Keyboard, pointer and clipboard input (RFB client messages 4, 5, 6)
    // counts as user activity: typing in a desktop keeps the vault unlocked.
    // Periodic update requests (also sent by view-only tiles) do not.
    if matches!(data.first(), Some(4..=6)) {
        state.touch();
    }
    // The registry lock is not held while waiting for room in the queue.
    let tx = state
        .vnc_sessions
        .lock()
        .await
        .get(&session_id)
        .map(|s| s.tx.clone())
        .ok_or_else(|| AppError::coded("vnc_closed", "the session is closed"))?;
    tx.send((seq, data))
        .await
        .map_err(|_| AppError::coded("vnc_closed", "the session is closed"))
}

/// The interface consumed `bytes` of server data (flow control).
#[tauri::command]
pub async fn vnc_ack(state: S<'_>, session_id: String, bytes: u64) -> AppResult<()> {
    use std::sync::atomic::Ordering;
    let flow = state
        .vnc_sessions
        .lock()
        .await
        .get(&session_id)
        .map(|s| s.flow.clone());
    if let Some(flow) = flow {
        let _ = flow
            .unacked
            .try_update(Ordering::AcqRel, Ordering::Acquire, |u| {
                Some(u.saturating_sub(bytes))
            });
        // A stored permit: a reader that checks before waiting still wakes.
        flow.acked.notify_one();
    }
    Ok(())
}

/// Closes a session (also fine if it already ended).
#[tauri::command]
pub async fn vnc_close(state: S<'_>, session_id: String) -> AppResult<()> {
    close(&state, &session_id).await;
    Ok(())
}

async fn close(state: &AppState, session_id: &str) {
    let removed = state.vnc_sessions.lock().await.remove(session_id);
    if let Some(s) = removed {
        for t in s.tasks {
            t.abort();
        }
        let _ = state.app.emit(
            "vnc://closed",
            VncClosed {
                session_id: session_id.to_string(),
                code: None,
                message: None,
            },
        );
    }
}

/// Closes every session (vault lock, reload).
pub async fn close_all(state: &AppState) {
    let ids: Vec<String> = state.vnc_sessions.lock().await.keys().cloned().collect();
    for id in ids {
        close(state, &id).await;
    }
}

#[tauri::command]
pub async fn vnc_close_all(state: S<'_>) -> AppResult<()> {
    close_all(&state).await;
    Ok(())
}

/// Saves a PNG screenshot of a desktop: the user picks the file in the
/// native dialog (the interface never chooses a path). Returns the path, or
/// `None` when cancelled.
#[tauri::command]
pub async fn vnc_save_screenshot(
    app: tauri::AppHandle,
    name: String,
    png: Vec<u8>,
) -> AppResult<Option<String>> {
    const SIGNATURE: &[u8] = b"\x89PNG\r\n\x1a\n";
    if !png.starts_with(SIGNATURE) {
        return Err(AppError::coded("invalid", "not a PNG image"));
    }
    let safe: String = name
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '-'
            }
        })
        .take(80)
        .collect();
    let date = kiitos_core::date_ymd(kiitos_core::now_ms());
    let Some(path) = crate::commands::portable::pick_save(
        &app,
        &format!("{safe}-{date}.png"),
        "Imagen PNG",
        &["png"],
    )
    .await
    else {
        return Ok(None);
    };
    tokio::fs::write(&path, png)
        .await
        .map_err(|e| AppError::coded("io", e.to_string()))?;
    Ok(Some(path.display().to_string()))
}
