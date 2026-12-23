//! Terminal sessions (SSH and local). Output goes through an IPC channel as
//! raw bytes; the end of a session is announced with `terminal://exit`.

use std::sync::Arc;

use kiitos_ssh::shell::{ShellEvent, ShellInput};
use kiitos_term_local::{LocalEvent, LocalShellSpec, LocalTerminal};
use serde::Serialize;
use tauri::ipc::{Channel, InvokeResponseBody};
use tauri::{Emitter, State};
use tokio::sync::mpsc;
use ts_rs::TS;

use crate::error::{AppError, AppResult};
use crate::state::{AppState, TermSession};

type S<'a> = State<'a, Arc<AppState>>;

#[derive(Clone, Serialize, TS)]
#[ts(export)]
pub struct TerminalExit {
    pub session_id: String,
    pub code: Option<u32>,
}

#[derive(Serialize, TS)]
#[ts(export)]
pub struct OpenedTerminal {
    pub session_id: String,
    pub title: String,
}

/// Coalesces small chunks to reduce IPC overhead.
fn spawn_pump<E: Send + 'static>(
    app: tauri::AppHandle,
    session_id: String,
    mut rx: mpsc::UnboundedReceiver<E>,
    on_output: Channel,
    split: fn(E) -> Result<Vec<u8>, Option<u32>>,
    state: Arc<AppState>,
) {
    tauri::async_runtime::spawn(async move {
        loop {
            let Some(first) = rx.recv().await else { break };
            let mut buf = match split(first) {
                Ok(b) => b,
                Err(code) => {
                    finish(&app, &state, &session_id, code).await;
                    return;
                }
            };
            let mut exit = None;
            while buf.len() < 256 * 1024 {
                match rx.try_recv() {
                    Ok(ev) => match split(ev) {
                        Ok(b) => buf.extend(b),
                        Err(code) => {
                            exit = Some(code);
                            break;
                        }
                    },
                    Err(_) => break,
                }
            }
            if on_output.send(InvokeResponseBody::Raw(buf)).is_err() {
                break;
            }
            if let Some(code) = exit {
                finish(&app, &state, &session_id, code).await;
                return;
            }
        }
        finish(&app, &state, &session_id, None).await;
    });
}

async fn finish(app: &tauri::AppHandle, state: &AppState, session_id: &str, code: Option<u32>) {
    state.sessions.lock().await.remove(session_id);
    let _ = app.emit(
        "terminal://exit",
        TerminalExit {
            session_id: session_id.to_string(),
            code,
        },
    );
}

#[tauri::command]
pub async fn terminal_open_ssh(
    state: S<'_>,
    app: tauri::AppHandle,
    host_id: String,
    cols: u32,
    rows: u32,
    on_output: Channel,
) -> AppResult<OpenedTerminal> {
    state.vault().await?;
    let st = state.inner().clone();
    let conn = crate::connect::connection(&st, &host_id).await?;
    let resolved = st.db.resolve_host(&host_id).await?;
    let (tx, rx) = mpsc::unbounded_channel();
    let opened = kiitos_ssh::shell::open_shell(
        &conn,
        cols,
        rows,
        &resolved.env,
        resolved.startup_command.as_deref(),
        tx.clone(),
    )
    .await;
    // A pooled connection may have died silently: retry once with a fresh one.
    let input = match opened {
        Ok(i) => i,
        Err(_) => {
            crate::connect::disconnect(&st, &host_id).await;
            let conn = crate::connect::connection(&st, &host_id).await?;
            kiitos_ssh::shell::open_shell(
                &conn,
                cols,
                rows,
                &resolved.env,
                resolved.startup_command.as_deref(),
                tx,
            )
            .await?
        }
    };
    let session_id = kiitos_core::new_id();
    st.sessions
        .lock()
        .await
        .insert(session_id.clone(), TermSession::Ssh { host_id, input });
    spawn_pump(
        app,
        session_id.clone(),
        rx,
        on_output,
        |e| match e {
            ShellEvent::Output(b) => Ok(b),
            ShellEvent::Exit(c) => Err(c),
        },
        st,
    );
    Ok(OpenedTerminal {
        session_id,
        title: resolved.name,
    })
}

/// Opens a terminal session running `command` on the host (for example a
/// shell inside a container) instead of the login shell.
#[allow(clippy::too_many_arguments)]
pub async fn open_command_terminal(
    st: &Arc<AppState>,
    app: tauri::AppHandle,
    host_id: &str,
    command: &str,
    title: &str,
    cols: u32,
    rows: u32,
    on_output: Channel,
) -> AppResult<OpenedTerminal> {
    let conn = crate::connect::connection(st, host_id).await?;
    let (tx, rx) = mpsc::unbounded_channel();
    let input = kiitos_ssh::shell::open_command(&conn, cols, rows, command, tx).await?;
    let session_id = kiitos_core::new_id();
    st.sessions.lock().await.insert(
        session_id.clone(),
        TermSession::Ssh {
            host_id: host_id.to_string(),
            input,
        },
    );
    spawn_pump(
        app,
        session_id.clone(),
        rx,
        on_output,
        |e| match e {
            ShellEvent::Output(b) => Ok(b),
            ShellEvent::Exit(c) => Err(c),
        },
        st.clone(),
    );
    Ok(OpenedTerminal {
        session_id,
        title: title.to_string(),
    })
}

#[tauri::command]
pub async fn terminal_open_local(
    state: S<'_>,
    app: tauri::AppHandle,
    program: Option<String>,
    cols: u16,
    rows: u16,
    on_output: Channel,
) -> AppResult<OpenedTerminal> {
    state.vault().await?;
    let st = state.inner().clone();
    let configured = st.settings().await.terminal.local_shell;
    let spec = LocalShellSpec {
        program: program.or(configured),
        ..Default::default()
    };
    let title = spec
        .program
        .clone()
        .unwrap_or_else(kiitos_term_local::default_shell);
    let (tx, rx) = mpsc::unbounded_channel();
    let term = LocalTerminal::spawn(&spec, cols, rows, tx)?;
    let session_id = kiitos_core::new_id();
    st.sessions
        .lock()
        .await
        .insert(session_id.clone(), TermSession::Local { term });
    spawn_pump(
        app,
        session_id.clone(),
        rx,
        on_output,
        |e| match e {
            LocalEvent::Output(b) => Ok(b),
            LocalEvent::Exit(c) => Err(c),
        },
        st,
    );
    let short = std::path::Path::new(&title)
        .file_name()
        .map(|f| f.to_string_lossy().into_owned())
        .unwrap_or(title);
    Ok(OpenedTerminal {
        session_id,
        title: short,
    })
}

async fn write_one(state: &AppState, session_id: &str, data: &[u8]) -> AppResult<()> {
    // Take a handle and release the session lock before writing: a local
    // program that stops reading must not block every other session.
    let target = {
        let sessions = state.sessions.lock().await;
        match sessions.get(session_id) {
            Some(TermSession::Ssh { input, .. }) => Ok(input.clone()),
            Some(TermSession::Local { term }) => Err(Some(term.clone())),
            None => Err(None),
        }
    };
    match target {
        Ok(input) => input
            .send(ShellInput::Data(data.to_vec()))
            .map_err(|_| AppError::coded("ssh_closed", "session closed")),
        Err(Some(term)) => {
            let data = data.to_vec();
            tokio::task::spawn_blocking(move || term.write(&data))
                .await
                .map_err(|e| AppError::coded("local_terminal", e.to_string()))??;
            Ok(())
        }
        Err(None) => Err(AppError::coded("not_found", "session not found")),
    }
}

#[tauri::command]
pub async fn terminal_write(state: S<'_>, session_id: String, data: String) -> AppResult<()> {
    state.vault().await?;
    state.touch();
    write_one(&state, &session_id, data.as_bytes()).await
}

/// Sends the same input to several sessions (broadcast mode).
#[tauri::command]
pub async fn terminal_broadcast(
    state: S<'_>,
    session_ids: Vec<String>,
    data: String,
) -> AppResult<()> {
    state.vault().await?;
    state.touch();
    for id in session_ids {
        let _ = write_one(&state, &id, data.as_bytes()).await;
    }
    Ok(())
}

#[tauri::command]
pub async fn terminal_resize(
    state: S<'_>,
    session_id: String,
    cols: u32,
    rows: u32,
) -> AppResult<()> {
    state.vault().await?;
    let sessions = state.sessions.lock().await;
    match sessions.get(&session_id) {
        Some(TermSession::Ssh { input, .. }) => {
            let _ = input.send(ShellInput::Resize { cols, rows });
        }
        Some(TermSession::Local { term }) => {
            term.resize(
                u16::try_from(cols).unwrap_or(80),
                u16::try_from(rows).unwrap_or(24),
            )?;
        }
        None => {}
    }
    Ok(())
}

#[tauri::command]
pub async fn terminal_close(state: S<'_>, session_id: String) -> AppResult<()> {
    if let Some(s) = state.sessions.lock().await.remove(&session_id) {
        match s {
            TermSession::Ssh { input, .. } => {
                let _ = input.send(ShellInput::Close);
            }
            TermSession::Local { term } => term.kill(),
        }
    }
    Ok(())
}

/// Hosts with an open terminal, for the status bar.
#[tauri::command]
pub async fn terminal_sessions(state: S<'_>) -> AppResult<Vec<String>> {
    state.vault().await?;
    Ok(state
        .sessions
        .lock()
        .await
        .values()
        .filter_map(|s| match s {
            TermSession::Ssh { host_id, .. } => Some(host_id.clone()),
            TermSession::Local { .. } => None,
        })
        .collect())
}

/// Runs a single command on a host (used by key deployment and quick actions).
#[tauri::command]
pub async fn host_exec(
    state: S<'_>,
    host_id: String,
    command: String,
) -> AppResult<kiitos_ssh::ExecOutput> {
    state.vault().await?;
    let st = state.inner().clone();
    let conn = crate::connect::connection(&st, &host_id).await?;
    Ok(conn.exec(&command, 256 * 1024).await?)
}

/// Opens a connection and closes it, to test the settings of a host.
#[tauri::command]
pub async fn host_test_connection(state: S<'_>, host_id: String) -> AppResult<String> {
    state.vault().await?;
    let st = state.inner().clone();
    let conn = crate::connect::connect_fresh(&st, &host_id).await?;
    let out = conn.exec("uname -sr 2>/dev/null || ver", 4096).await?;
    conn.disconnect().await;
    Ok(out.stdout.trim().to_string())
}
