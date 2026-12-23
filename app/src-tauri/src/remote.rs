//! Commands on a host over SSH, as the SSH user or through sudo (ADR 0010).
//!
//! sudo: `sudo -n` first (NOPASSWD). Otherwise the password comes from this
//! run's memory or from the vault and goes only through stdin with
//! `sudo -k -S -p ''` (with `LC_ALL=C`, so its messages can be recognised on
//! any server language): `-k` makes sudo read it on every call, so a cached
//! sudo session can never pass the password on to the command's input.

use std::sync::Arc;

use kiitos_ssh::ExecOutput;
use zeroize::Zeroizing;

use crate::error::{AppError, AppResult};
use crate::state::AppState;

/// Quotes `s` for a POSIX shell.
pub fn sh_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', r"'\''"))
}

/// How sudo behaves on a host, learned once per run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SudoMode {
    NoPassword,
    Password,
}

const MAX_OUTPUT: usize = 4 * 1024 * 1024;

/// Detects sudo's own failures in stderr. Only sudo's lines count (they
/// start with `sudo:`, plus its "Sorry, try again."), so a command or log
/// that prints such words is never taken for a rejected password.
fn sudo_failure(stderr: &str) -> Option<AppError> {
    for line in stderr.lines().map(str::trim) {
        let l = line.to_lowercase();
        let Some(msg) = l.strip_prefix("sudo:").map(str::trim) else {
            continue;
        };
        if msg.contains("incorrect password")
            || msg.contains("no password was provided")
            || msg.contains("a password is required")
        {
            return Some(AppError::coded(
                "sudo_wrong_password",
                "sudo rejected the password",
            ));
        }
        if msg.contains("not in the sudoers")
            || msg.contains("is not allowed to")
            || msg.contains("may not run sudo")
        {
            return Some(AppError::coded("sudo_denied", "the user cannot use sudo"));
        }
    }
    let l = stderr.to_lowercase();
    // `sudo: command not found` (also as `bash: line 1: …`), `sh: sudo: not found`.
    if l.contains("sudo: command not found") || l.contains("sudo: not found") {
        return Some(AppError::coded("sudo_denied", "sudo is not installed"));
    }
    None
}

pub async fn sudo_mode(state: &Arc<AppState>, host_id: &str) -> AppResult<SudoMode> {
    if let Some(m) = state.sudo_modes.lock().await.get(host_id) {
        return Ok(*m);
    }
    let conn = crate::connect::connection(state, host_id).await?;
    // `-k`: a cached sudo session must not pass for NOPASSWD; `sh -c` is
    // what actions run, and sudoers may treat it differently from `true`.
    let out = conn.exec("LC_ALL=C sudo -k -n -- sh -c true", 4096).await?;
    let mode = if out.exit_code == Some(0) {
        SudoMode::NoPassword
    } else if let Some(e @ AppError::Coded("sudo_denied", _)) = sudo_failure(&out.stderr) {
        return Err(e);
    } else {
        SudoMode::Password
    };
    state
        .sudo_modes
        .lock()
        .await
        .insert(host_id.to_string(), mode);
    Ok(mode)
}

/// Where sudo passwords of a host are valid: `user@address:port`, then each
/// jump host (`… via user@jump:22`). A
/// password is never sent once the host points somewhere else.
pub async fn destination(state: &AppState, host_id: &str) -> AppResult<String> {
    // The whole route: the same private address behind another jump host
    // is another server.
    let chain = crate::connect::resolve_chain(state, host_id).await?;
    Ok(chain
        .iter()
        .map(|h| format!("{}@{}:{}", h.username, h.address, h.port))
        .collect::<Vec<_>>()
        .join(" via "))
}

/// What the vault stores for a remembered sudo password.
#[derive(serde::Serialize, serde::Deserialize)]
pub struct StoredSudo {
    pub destination: String,
    pub password: String,
}

/// The sudo password for a host: this run's memory, then the vault; only
/// for the destination it was given for (otherwise it is forgotten).
async fn sudo_password(state: &Arc<AppState>, host_id: &str) -> AppResult<Zeroizing<String>> {
    let dest = destination(state, host_id).await?;
    {
        let mut cache = state.sudo_passwords.lock().await;
        match cache.get(host_id) {
            Some((d, pw)) if *d == dest => return Ok(pw.clone()),
            Some(_) => {
                cache.remove(host_id);
            }
            None => {}
        }
    }
    let vault = state.vault().await?;
    if let Some(sid) = state.db.host_sudo_secret(host_id).await? {
        let bytes = state.db.get_secret(&vault, &sid).await?;
        let stored: Option<StoredSudo> = serde_json::from_slice(&bytes).ok();
        match stored {
            Some(s) if s.destination == dest => {
                let pw = Zeroizing::new(s.password);
                cache_if_unlocked(state, &vault, host_id, &dest, &pw).await?;
                return Ok(pw);
            }
            _ => {
                tracing::info!("forgetting a sudo password stored for another destination");
                state
                    .db
                    .set_host_sudo_password(&vault, host_id, None)
                    .await?;
            }
        }
    }
    Err(AppError::coded(
        "sudo_password_required",
        "this host needs the sudo password",
    ))
}

/// Keeps a sudo password for this run, unless the vault was locked (or
/// replaced) since `vault` was taken: the lock already cleared the cache.
pub async fn cache_if_unlocked(
    state: &AppState,
    vault: &Arc<kiitos_vault::UnlockedVault>,
    host_id: &str,
    destination: &str,
    password: &Zeroizing<String>,
) -> AppResult<()> {
    let mut cache = state.sudo_passwords.lock().await;
    match state.vault_if_unlocked().await {
        Some(v) if Arc::ptr_eq(&v, vault) => {
            cache.insert(
                host_id.to_string(),
                (destination.to_string(), password.clone()),
            );
            Ok(())
        }
        _ => Err(AppError::Core(kiitos_core::CoreError::Locked)),
    }
}

/// The remote command line and the stdin prefix that carries the password.
async fn prepare(
    state: &Arc<AppState>,
    host_id: &str,
    command: &str,
    sudo: bool,
) -> AppResult<(String, Option<Zeroizing<Vec<u8>>>)> {
    if !sudo {
        return Ok((command.to_string(), None));
    }
    // The command never reads the SSH input: if sudo does not consume the
    // password (a NOPASSWD rule added since), it still cannot reach it.
    let wrapped = sh_quote(&format!("exec </dev/null; {command}"));
    match sudo_mode(state, host_id).await? {
        SudoMode::NoPassword => Ok((format!("LC_ALL=C sudo -n -- sh -c {wrapped}"), None)),
        SudoMode::Password => {
            let pw = sudo_password(state, host_id).await?;
            let mut input = Zeroizing::new(Vec::with_capacity(pw.len() + 1));
            input.extend_from_slice(pw.as_bytes());
            input.push(b'\n');
            Ok((
                format!("LC_ALL=C sudo -k -S -p '' -- sh -c {wrapped}"),
                Some(input),
            ))
        }
    }
}

/// Forgets a password sudo rejected.
async fn check_sudo(
    state: &AppState,
    host_id: &str,
    sudo: bool,
    code: Option<u32>,
    stderr: &str,
) -> AppResult<()> {
    // sudo's failures always end the command with a non-zero status.
    if !sudo || code == Some(0) {
        return Ok(());
    }
    if let Some(e) = sudo_failure(stderr) {
        if matches!(e, AppError::Coded("sudo_wrong_password", _)) {
            state.sudo_passwords.lock().await.remove(host_id);
            // A remembered password that sudo rejects is forgotten too.
            if let Some(v) = state.vault_if_unlocked().await
                && let Err(err) = state.db.set_host_sudo_password(&v, host_id, None).await
            {
                tracing::warn!("could not forget the rejected sudo password: {err}");
            }
        }
        return Err(e);
    }
    Ok(())
}

/// The connection to use with a prepared sudo password: the same one before
/// and after preparing it, so the password goes only to the destination it
/// was checked for (a host edited meanwhile reconnects elsewhere).
async fn stable_connection(
    state: &Arc<AppState>,
    host_id: &str,
    before: &Arc<kiitos_ssh::SshConnection>,
) -> AppResult<Arc<kiitos_ssh::SshConnection>> {
    let now = crate::connect::connection(state, host_id).await?;
    if Arc::ptr_eq(before, &now) {
        Ok(now)
    } else {
        Err(AppError::coded("busy", "the host changed; try again"))
    }
}

/// Runs `command` (through `sh -c` when `sudo`) and collects its output.
pub async fn run(
    state: &Arc<AppState>,
    host_id: &str,
    command: &str,
    sudo: bool,
    stdin: Option<&[u8]>,
) -> AppResult<ExecOutput> {
    run_capped(state, host_id, command, sudo, stdin, MAX_OUTPUT).await
}

/// Like [`run`], keeping up to `max` bytes of each output stream.
pub async fn run_capped(
    state: &Arc<AppState>,
    host_id: &str,
    command: &str,
    sudo: bool,
    stdin: Option<&[u8]>,
    max: usize,
) -> AppResult<ExecOutput> {
    let before = crate::connect::connection(state, host_id).await?;
    run_on(state, host_id, &before, command, sudo, stdin, max).await
}

/// Like [`run_capped`] on a connection the caller already holds (several
/// steps on the same server); fails with `busy` if the host now points
/// elsewhere.
pub async fn run_on(
    state: &Arc<AppState>,
    host_id: &str,
    before: &Arc<kiitos_ssh::SshConnection>,
    command: &str,
    sudo: bool,
    stdin: Option<&[u8]>,
    max: usize,
) -> AppResult<ExecOutput> {
    if sudo && stdin.is_some() {
        // With sudo, input could not be told apart from the password.
        return Err(AppError::coded("invalid", "no input with sudo"));
    }
    let (line, prefix) = prepare(state, host_id, command, sudo).await?;
    let mut input: Option<Vec<u8>> = prefix.map(|p| p.to_vec());
    if let Some(extra) = stdin {
        input.get_or_insert_with(Vec::new).extend_from_slice(extra);
    }
    let conn = stable_connection(state, host_id, before).await?;
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = conn
        .exec_streaming(
            &line,
            input.map(Zeroizing::new).map(|z| z.to_vec()),
            |data, is_err| {
                let buf = if is_err { &mut err } else { &mut out };
                if buf.len() < max {
                    buf.extend_from_slice(&data[..data.len().min(max - buf.len())]);
                }
            },
        )
        .await?;
    let stderr = String::from_utf8_lossy(&err).into_owned();
    check_sudo(state, host_id, sudo, code, &stderr).await?;
    Ok(ExecOutput {
        exit_code: code,
        stdout: String::from_utf8_lossy(&out).into_owned(),
        stderr,
    })
}

/// Runs `command` streaming its output (stdout and stderr) to `on_output`
/// until it ends or the future is dropped (which stops it remotely).
pub async fn stream<F>(
    state: &Arc<AppState>,
    host_id: &str,
    command: &str,
    sudo: bool,
    on_output: F,
) -> AppResult<Option<u32>>
where
    F: FnMut(&[u8]) + Send,
{
    let before = crate::connect::connection(state, host_id).await?;
    stream_on(state, host_id, &before, command, sudo, on_output).await
}

/// Like [`stream`] on a connection the caller already holds (several steps
/// on the same server); fails with `busy` if the host now points elsewhere.
pub async fn stream_on<F>(
    state: &Arc<AppState>,
    host_id: &str,
    before: &Arc<kiitos_ssh::SshConnection>,
    command: &str,
    sudo: bool,
    mut on_output: F,
) -> AppResult<Option<u32>>
where
    F: FnMut(&[u8]) + Send,
{
    let (line, prefix) = prepare(state, host_id, command, sudo).await?;
    let conn = stable_connection(state, host_id, before).await?;
    let mut head = Vec::new();
    let code = conn
        .exec_streaming(&line, prefix.map(|p| p.to_vec()), |data, is_err| {
            if is_err && head.len() < 4096 {
                head.extend_from_slice(data);
            }
            on_output(data);
        })
        .await?;
    check_sudo(state, host_id, sudo, code, &String::from_utf8_lossy(&head)).await?;
    Ok(code)
}

/// Checks a sudo password on the host without running anything else.
/// Checks a sudo password on `conn` (the connection the caller verified
/// points at the expected destination).
pub async fn verify_sudo_password(
    conn: &kiitos_ssh::SshConnection,
    password: &str,
) -> AppResult<()> {
    let mut input = Zeroizing::new(password.as_bytes().to_vec());
    input.push(b'\n');
    let mut err = Vec::new();
    let code = conn
        .exec_streaming(
            "LC_ALL=C sudo -k -S -p '' -- true",
            Some(input.to_vec()),
            |d, is_err| {
                if is_err && err.len() < 4096 {
                    err.extend_from_slice(d);
                }
            },
        )
        .await?;
    if code == Some(0) {
        return Ok(());
    }
    Err(sudo_failure(&String::from_utf8_lossy(&err))
        .unwrap_or_else(|| AppError::coded("sudo_wrong_password", "sudo rejected the password")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quoting_survives_single_quotes() {
        assert_eq!(sh_quote("echo 'hi'"), r"'echo '\''hi'\'''");
        assert_eq!(sh_quote(""), "''");
    }

    #[test]
    fn sudo_messages_are_recognised() {
        assert!(matches!(
            sudo_failure("Sorry, try again.\nsudo: 1 incorrect password attempt"),
            Some(AppError::Coded("sudo_wrong_password", _))
        ));
        assert!(matches!(
            sudo_failure("sudo: kiitos is not in the sudoers file."),
            Some(AppError::Coded("sudo_denied", _))
        ));
        // A log line that only mentions such words is not sudo talking.
        assert!(sudo_failure("app: login failed: incorrect password\nSorry, try again").is_none());
        assert!(matches!(
            sudo_failure("bash: line 1: sudo: command not found"),
            Some(AppError::Coded("sudo_denied", _))
        ));
        assert!(sudo_failure("nginx: configuration file test is successful").is_none());
    }
}
