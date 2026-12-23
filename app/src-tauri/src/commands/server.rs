//! Shared pieces for actions on servers (ADR 0010): sudo passwords, the
//! local action log and live log streams.

use std::sync::Arc;

use kiitos_core::audit::{AuditEntry, AuditFilter, AuditInput};
use kiitos_core::new_id;
use serde::{Deserialize, Serialize};
use tauri::ipc::{Channel, InvokeResponseBody};
use tauri::{Emitter, State};
use ts_rs::TS;
use zeroize::Zeroizing;

use crate::error::{AppError, AppResult};
use crate::remote::{self, SudoMode, sh_quote};
use crate::state::AppState;

type S<'a> = State<'a, Arc<AppState>>;

// ------------------------------------------------------------------ sudo

#[derive(Serialize, TS)]
#[ts(export)]
pub struct SudoStatus {
    /// sudo asks for a password on this host (no NOPASSWD rule).
    pub needs_password: bool,
    /// A password is stored in the vault for this host.
    pub remembered: bool,
    /// Actions with sudo can run now without asking.
    pub ready: bool,
}

#[tauri::command]
pub async fn sudo_status(state: S<'_>, host_id: String) -> AppResult<SudoStatus> {
    state.vault().await?;
    let st = state.inner().clone();
    let mode = remote::sudo_mode(&st, &host_id).await?;
    let remembered = st.db.host_sudo_secret(&host_id).await?.is_some();
    let cached = st.sudo_passwords.lock().await.contains_key(&host_id);
    Ok(SudoStatus {
        needs_password: mode == SudoMode::Password,
        remembered,
        ready: mode == SudoMode::NoPassword || cached || remembered,
    })
}

/// Checks the sudo password on the host and keeps it for this run;
/// `remember` also stores it in the vault.
#[tauri::command]
pub async fn sudo_set_password(
    state: S<'_>,
    host_id: String,
    password: String,
    remember: bool,
) -> AppResult<()> {
    let password = Zeroizing::new(password);
    let st = state.inner().clone();
    let vault = st.vault().await?;
    let before = crate::connect::connection(&st, &host_id).await?;
    let dest = remote::destination(&st, &host_id).await?;
    // Same destination as `before`, or the password is not sent at all.
    if !Arc::ptr_eq(&before, &crate::connect::connection(&st, &host_id).await?) {
        return Err(AppError::coded("busy", "the host changed; try again"));
    }
    remote::verify_sudo_password(&before, &password).await?;
    // The password was checked on this connection's server: keep it only
    // if the host still points there.
    if !Arc::ptr_eq(&before, &crate::connect::connection(&st, &host_id).await?) {
        return Err(AppError::coded("busy", "the host changed; try again"));
    }
    // Refused if the vault locked while the host was checking it.
    remote::cache_if_unlocked(&st, &vault, &host_id, &dest, &password).await?;
    st.sudo_modes
        .lock()
        .await
        .insert(host_id.clone(), SudoMode::Password);
    if remember {
        let stored = Zeroizing::new(
            serde_json::to_vec(&remote::StoredSudo {
                destination: dest,
                password: password.to_string(),
            })
            .map_err(|e| AppError::coded("json", e.to_string()))?,
        );
        st.db
            .set_host_sudo_password(&vault, &host_id, Some(&stored))
            .await?;
    }
    Ok(())
}

/// Forgets the sudo password (this run and the vault).
#[tauri::command]
pub async fn sudo_forget(state: S<'_>, host_id: String) -> AppResult<()> {
    let vault = state.vault().await?;
    state.sudo_passwords.lock().await.remove(&host_id);
    state
        .db
        .set_host_sudo_password(&vault, &host_id, None)
        .await?;
    Ok(())
}

// ------------------------------------------------------------------ action log

#[tauri::command]
pub async fn audit_list(state: S<'_>, filter: AuditFilter) -> AppResult<Vec<AuditEntry>> {
    state.vault().await?;
    Ok(state.db.audit_list(&filter).await?)
}

/// Records an action; a failure to record never hides the action's result.
pub async fn record(
    state: &AppState,
    host_id: &str,
    module: &str,
    action: &str,
    target: &str,
    result: &Result<(), String>,
) {
    let (ok, detail) = match result {
        Ok(()) => (true, ""),
        Err(e) => (false, e.as_str()),
    };
    if let Err(e) = state
        .db
        .audit(AuditInput {
            host_id: Some(host_id),
            module,
            action,
            target,
            ok,
            detail,
        })
        .await
    {
        tracing::warn!("could not record the action in the log: {e}");
    }
}

// ------------------------------------------------------------------ log streams

/// Where to read logs from.
#[derive(Debug, Clone, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[ts(export)]
pub enum LogSource {
    /// `journalctl -f`, the whole system or one unit; `priority` 0 (emerg) to 7 (debug).
    Journal {
        unit: Option<String>,
        priority: Option<u8>,
        sudo: bool,
    },
    /// `tail -F` of a file.
    File { path: String, sudo: bool },
    /// `docker logs -f` of a container (name or id).
    Docker { container: String, sudo: bool },
}

#[derive(Clone, Serialize, TS)]
#[ts(export)]
pub struct LogStreamEnd {
    pub stream_id: String,
    pub code: Option<u32>,
    /// Error code when the stream could not run (e.g. `sudo_password_required`).
    pub error: Option<String>,
    pub detail: Option<String>,
}

/// Names of units and containers: no shell syntax.
/// systemd unit names: like [`safe_name`] plus `\` (systemd escapes
/// instance names as `\xNN`); always used quoted.
pub(crate) fn safe_unit(s: &str) -> AppResult<&str> {
    let ok = !s.is_empty()
        && s.len() <= 256
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || "@._:-\\".contains(c))
        && !s.starts_with('-');
    if ok {
        Ok(s)
    } else {
        Err(AppError::coded("invalid", "invalid unit name"))
    }
}

pub(crate) fn safe_name(s: &str) -> AppResult<&str> {
    let ok = !s.is_empty()
        && s.len() <= 256
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || "@._:-/".contains(c))
        && !s.starts_with('-');
    if ok {
        Ok(s)
    } else {
        Err(AppError::coded("invalid", "invalid name"))
    }
}

pub fn log_command(source: &LogSource, lines: u32) -> AppResult<(String, bool)> {
    let lines = lines.clamp(0, 10_000);
    Ok(match source {
        LogSource::Journal {
            unit,
            priority,
            sudo,
        } => {
            let mut cmd = format!("journalctl -f -n {lines} -o short-iso --no-pager");
            if let Some(u) = unit {
                cmd.push_str(&format!(" -u {}", sh_quote(safe_unit(u)?)));
            }
            if let Some(p) = priority {
                cmd.push_str(&format!(" -p {}", (*p).min(7)));
            }
            (cmd, *sudo)
        }
        LogSource::File { path, sudo } => {
            if path.is_empty() || path.contains('\0') {
                return Err(AppError::coded("invalid", "invalid path"));
            }
            (format!("tail -n {lines} -F -- {}", sh_quote(path)), *sudo)
        }
        LogSource::Docker { container, sudo } => (
            format!(
                "docker logs -f --tail {lines} --timestamps {}",
                sh_quote(safe_name(container)?)
            ),
            *sudo,
        ),
    })
}

/// Starts following a log; output arrives as raw bytes on `on_output`, the
/// end is announced with `logs://end`.
#[tauri::command]
pub async fn log_stream_start(
    state: S<'_>,
    host_id: String,
    source: LogSource,
    lines: u32,
    on_output: Channel,
) -> AppResult<String> {
    state.vault().await?;
    let (command, sudo) = log_command(&source, lines)?;
    start_stream(state.inner(), host_id, command, sudo, on_output, None).await
}

/// A stream in the registry: how to stop it and what to record if it is
/// stopped before it ends (an interrupted change must be in the log too).
pub struct RunningStream {
    pub abort: tokio::task::AbortHandle,
    pub host_id: String,
    pub audit: Option<StreamAudit>,
}

/// Stops a stream, recording an interrupted audited action as cancelled.
async fn cancel(state: &AppState, stream: RunningStream) {
    stream.abort.abort();
    if let Some(a) = stream.audit {
        let outcome = Err("cancelled by the user".to_string());
        record(
            state,
            &stream.host_id,
            a.module,
            a.action,
            &a.target,
            &outcome,
        )
        .await;
    }
}

/// What to record in the action log when a stream ends.
#[derive(Clone)]
pub struct StreamAudit {
    pub module: &'static str,
    pub action: &'static str,
    pub target: String,
}

/// Runs `command` on the host streaming its output to `on_output`; the end
/// is announced with `logs://end` (and recorded when `audit` is given).
/// Stops when `log_stream_stop` is called, the vault locks, or nobody
/// listens any more.
pub async fn start_stream(
    st: &Arc<AppState>,
    host_id: String,
    command: String,
    sudo: bool,
    on_output: Channel,
    audit: Option<StreamAudit>,
) -> AppResult<String> {
    start_stream_on(st, host_id, None, command, sudo, on_output, audit).await
}

/// Like [`start_stream`], optionally on a connection the caller pinned (the
/// command then runs on the server its preparation checked).
pub async fn start_stream_on(
    st: &Arc<AppState>,
    host_id: String,
    pinned: Option<Arc<kiitos_ssh::SshConnection>>,
    command: String,
    sudo: bool,
    on_output: Channel,
    audit: Option<StreamAudit>,
) -> AppResult<String> {
    let id = new_id();
    let stream_id = id.clone();
    let task_state = st.clone();
    let entry_host = host_id.clone();
    let entry_audit = audit.clone();
    // Registered before the task runs, so a fast end always finds its entry;
    // the vault is checked with the registry held, so a lock (which takes
    // the key, then drains the registry) never misses this stream.
    let mut streams = st.log_streams.lock().await;
    st.vault().await?;
    let task = tauri::async_runtime::spawn(async move {
        let st = task_state;
        // Nobody listening any more (the page reloaded): stop the stream,
        // which also ends the remote command.
        let gone = tokio::sync::Notify::new();
        let result = tokio::select! {
            r = async {
                let send = |data: &[u8]| {
                    if on_output.send(InvokeResponseBody::Raw(data.to_vec())).is_err() {
                        gone.notify_one();
                    }
                };
                match &pinned {
                    Some(conn) => remote::stream_on(&st, &host_id, conn, &command, sudo, send).await,
                    None => remote::stream(&st, &host_id, &command, sudo, send).await,
                }
            } => r,
            () = gone.notified() => Ok(None),
        };
        // Ended on its own: whoever stops it from now on finds nothing (and
        // records nothing twice).
        if st.log_streams.lock().await.remove(&stream_id).is_none() {
            return;
        }
        let (code, error, detail) = match &result {
            Ok(code) => (*code, None, None),
            Err(e) => {
                let p = serde_json::to_value(e).unwrap_or_default();
                (
                    None,
                    p.get("code").and_then(|c| c.as_str()).map(str::to_string),
                    p.get("detail").and_then(|c| c.as_str()).map(str::to_string),
                )
            }
        };
        if let Some(a) = audit {
            let outcome = match (&result, code) {
                (Ok(_), Some(0)) => Ok(()),
                (Ok(_), c) => Err(format!(
                    "exit code {}",
                    c.map_or("?".into(), |c| c.to_string())
                )),
                (Err(e), _) => Err(e.to_string()),
            };
            record(&st, &host_id, a.module, a.action, &a.target, &outcome).await;
        }
        let _ = st.app.emit(
            "logs://end",
            LogStreamEnd {
                stream_id,
                code,
                error,
                detail,
            },
        );
    });
    streams.insert(
        id.clone(),
        RunningStream {
            abort: task.inner().abort_handle(),
            host_id: entry_host,
            audit: entry_audit,
        },
    );
    drop(streams);
    Ok(id)
}

/// Stops every log stream: the interface calls it when it (re)loads, so
/// streams of a previous page never keep running unseen.
#[tauri::command]
pub async fn log_stream_stop_all(state: S<'_>) -> AppResult<()> {
    stop_all_streams(&state).await;
    Ok(())
}

pub async fn stop_all_streams(state: &AppState) {
    let running: Vec<RunningStream> = state
        .log_streams
        .lock()
        .await
        .drain()
        .map(|(_, s)| s)
        .collect();
    for stream in running {
        cancel(state, stream).await;
    }
}

/// Stops a log stream (the remote command ends with it).
#[tauri::command]
pub async fn log_stream_stop(state: S<'_>, stream_id: String) -> AppResult<()> {
    let stream = state.log_streams.lock().await.remove(&stream_id);
    if let Some(stream) = stream {
        cancel(&state, stream).await;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn log_commands_are_quoted_and_names_checked() {
        let (cmd, sudo) = log_command(
            &LogSource::File {
                path: "/var/log/nginx/it's.log".into(),
                sudo: true,
            },
            200,
        )
        .unwrap();
        assert_eq!(cmd, r"tail -n 200 -F -- '/var/log/nginx/it'\''s.log'");
        assert!(sudo);
        let (cmd, _) = log_command(
            &LogSource::Journal {
                unit: Some("nginx.service".into()),
                priority: Some(9),
                sudo: false,
            },
            50,
        )
        .unwrap();
        assert!(cmd.ends_with("-u 'nginx.service' -p 7"), "{cmd}");
        assert!(
            log_command(
                &LogSource::Docker {
                    container: "web; rm -rf /".into(),
                    sudo: false
                },
                10
            )
            .is_err()
        );
        assert!(
            log_command(
                &LogSource::Journal {
                    unit: Some("--help".into()),
                    priority: None,
                    sudo: false
                },
                10
            )
            .is_err()
        );
    }
}
