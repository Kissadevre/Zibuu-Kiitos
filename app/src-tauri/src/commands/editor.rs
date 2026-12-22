//! Remote (and local) file editor: open, save with conflict detection and a
//! `.bak` copy, sudo for root files, and validation. See docs/PLAN-1.1.md §2.

use std::sync::Arc;

use base64::Engine;
use kiitos_core::new_id;
use kiitos_sftp::Endpoint;
use kiitos_sftp::endpoint::{file_name, join, parent};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tauri::State;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use ts_rs::TS;

use crate::commands::server::record;
use crate::commands::sftp::{LOCAL, endpoint, sftp_err};
use crate::error::{AppError, AppResult};
use crate::remote::{self, sh_quote};
use crate::state::AppState;

type S<'a> = State<'a, Arc<AppState>>;

/// Files larger than this need `allow_large`.
pub const LARGE_FILE: u64 = 5 * 1024 * 1024;
/// Hard limit for anything the editor reads.
const MAX_FILE: u64 = 256 * 1024 * 1024;

#[derive(Debug, Clone, Serialize, TS)]
#[ts(export)]
pub struct EditorFile {
    pub path: String,
    /// Text (UTF-8; lossy when `read_only_reason` is `not_utf8`).
    pub content: String,
    pub size: u64,
    pub mtime: Option<i64>,
    /// SHA-256 of the bytes on disk when read: sent back on save.
    pub hash: String,
    pub mode: Option<u32>,
    /// `lf` or `crlf`.
    pub line_ending: String,
    pub read_only_reason: Option<String>,
    /// Read (and to be saved) through sudo.
    pub sudo: bool,
    /// Where it was read (`user@host:port` and jump route; `local`): saving
    /// is refused once the host points elsewhere.
    pub destination: String,
}

#[derive(Debug, Clone, Serialize, TS)]
#[ts(export)]
pub struct EditorConflict {
    /// What the file holds now.
    pub content: String,
    pub hash: String,
}

#[derive(Debug, Clone, Serialize, TS)]
#[ts(export)]
pub struct SaveOutcome {
    /// The file changed since it was opened: nothing was written.
    pub conflict: Option<EditorConflict>,
    /// New state after saving (content omitted).
    pub saved: Option<EditorFile>,
    /// Path of the `.bak` copy made before writing.
    pub backup_path: Option<String>,
    /// The folder did not allow the `.bak` copy: saved without it.
    pub backup_skipped: bool,
}

#[derive(Debug, Clone, Copy, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum ValidateKind {
    /// `nginx -t`
    Nginx,
    /// `sshd -t -f <file>`
    Sshd,
    /// `docker compose -f <file> config -q`
    Compose,
}

#[derive(Debug, Clone, Serialize, TS)]
#[ts(export)]
pub struct ValidationResult {
    pub ok: bool,
    pub output: String,
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn sha256(bytes: &[u8]) -> String {
    hex(&Sha256::digest(bytes))
}

fn line_ending(text: &str) -> &'static str {
    let crlf = text.matches("\r\n").count();
    let lf = text.matches('\n').count();
    if crlf > 0 && crlf * 2 >= lf {
        "crlf"
    } else {
        "lf"
    }
}

fn looks_binary(bytes: &[u8]) -> bool {
    bytes[..bytes.len().min(8192)].contains(&0)
}

fn permission_denied(e: &kiitos_sftp::SftpError) -> bool {
    let s = e.to_string().to_lowercase();
    s.contains("permission denied") || s.contains("permissiondenied")
}

fn sftp_or_denied(e: kiitos_sftp::SftpError) -> AppError {
    if permission_denied(&e) {
        AppError::coded("permission_denied", e.to_string())
    } else {
        sftp_err(e)
    }
}

/// Bytes plus metadata of a file as it is now.
struct Snapshot {
    bytes: Vec<u8>,
    size: u64,
    mtime: Option<i64>,
    mode: Option<u32>,
    /// Owner (uid, gid), known when read through sudo.
    owner: Option<(u32, u32)>,
}

async fn read_sftp(ep: &Endpoint, path: &str) -> AppResult<Snapshot> {
    read_sftp_limited(ep, path, MAX_FILE).await
}

/// Reads the real file behind `path`; a file over `limit` is refused before
/// reading (`large_file`, or `too_large` past [`MAX_FILE`]).
async fn read_sftp_limited(ep: &Endpoint, path: &str, limit: u64) -> AppResult<Snapshot> {
    // The real file: a link is read through its target on every endpoint.
    let real = resolve(ep, path).await?;
    let path = real.as_str();
    let entry = ep
        .stat(path)
        .await
        .map_err(sftp_or_denied)?
        .ok_or_else(|| AppError::coded("not_found", "file not found"))?;
    // `stat` follows links: only a regular file (devices, pipes and folders
    // could be endless or block).
    if entry.kind != kiitos_sftp::EntryKind::File {
        return Err(AppError::coded("invalid", "not a regular file"));
    }
    if entry.size > MAX_FILE {
        return Err(AppError::coded("too_large", entry.size.to_string()));
    }
    if entry.size > limit {
        return Err(AppError::coded("large_file", entry.size.to_string()));
    }
    let r = ep.open_read(path, 0).await.map_err(sftp_or_denied)?;
    let mut bytes = Vec::with_capacity(entry.size as usize);
    // Bounded even if the file grows while it is read.
    r.take(MAX_FILE + 1).read_to_end(&mut bytes).await?;
    if bytes.len() as u64 > MAX_FILE {
        return Err(AppError::coded("too_large", bytes.len().to_string()));
    }
    Ok(Snapshot {
        size: bytes.len() as u64,
        bytes,
        mtime: entry.mtime,
        mode: entry.mode,
        owner: None,
    })
}

/// Root reads a file: metadata of the target (links followed) and its bytes
/// as one base64 line.
fn sudo_read_script(path: &str, limit: u64) -> String {
    let p = sh_quote(path);
    format!(
        "[ -f {p} ] || {{ echo 'not a regular file' >&2; exit 3; }}; \
         S=$(stat -L -c %s -- {p}); [ \"$S\" -le {limit} ] || {{ echo \"$S\" >&2; exit 6; }}; \
         stat -L -c '%s %Y %a %u %g' -- {p} && base64 -w0 < {p}"
    )
}

/// Reads through sudo; files over `limit` bytes are refused before any of
/// their content is sent (`large_file`, or `too_large` past [`MAX_FILE`]).
async fn read_sudo(
    state: &Arc<AppState>,
    host_id: &str,
    path: &str,
    limit: u64,
    pinned: Option<&Arc<kiitos_ssh::SshConnection>>,
) -> AppResult<Snapshot> {
    let cmd = sudo_read_script(path, limit.min(MAX_FILE));
    // One base64 line: 4 characters per 3 bytes, plus the stat line.
    let cap = (MAX_FILE as usize).div_ceil(3) * 4 + 1024;
    let out = match pinned {
        Some(conn) => remote::run_on(state, host_id, conn, &cmd, true, None, cap).await?,
        None => remote::run_capped(state, host_id, &cmd, true, None, cap).await?,
    };
    if out.exit_code == Some(6) {
        let size: u64 = out.stderr.trim().parse().unwrap_or(u64::MAX);
        let code = if size > MAX_FILE {
            "too_large"
        } else {
            "large_file"
        };
        return Err(AppError::coded(code, size.to_string()));
    }
    if out.exit_code != Some(0) {
        return Err(AppError::coded(
            if out.exit_code == Some(3) {
                "not_found"
            } else {
                "sudo_command"
            },
            out.stderr.trim().to_string(),
        ));
    }
    let (head, body) = out.stdout.split_once('\n').unwrap_or((&out.stdout, ""));
    let f: Vec<&str> = head.split_whitespace().collect();
    let num = |i: usize| f.get(i).and_then(|v| v.parse::<i64>().ok());
    let clean: String = body.chars().filter(|c| !c.is_whitespace()).collect();
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(clean.as_bytes())
        .map_err(|e| AppError::coded("sudo_command", e.to_string()))?;
    // A capped or changing read must never become the text that is saved.
    match num(0) {
        Some(size) if size as u64 > MAX_FILE => {
            return Err(AppError::coded("too_large", size.to_string()));
        }
        Some(size) if size as usize == bytes.len() => {}
        _ => {
            return Err(AppError::coded(
                "sudo_command",
                "the file changed while it was read; try again",
            ));
        }
    }
    let owner = match (num(3), num(4)) {
        (Some(u), Some(g)) => Some((u as u32, g as u32)),
        _ => None,
    };
    Ok(Snapshot {
        size: bytes.len() as u64,
        bytes,
        mtime: num(1),
        mode: f.get(2).and_then(|m| u32::from_str_radix(m, 8).ok()),
        owner,
    })
}

async fn read_any(
    state: &Arc<AppState>,
    endpoint_id: &str,
    path: &str,
    sudo: bool,
) -> AppResult<Snapshot> {
    read_limited(state, endpoint_id, path, sudo, MAX_FILE).await
}

async fn read_limited(
    state: &Arc<AppState>,
    endpoint_id: &str,
    path: &str,
    sudo: bool,
    limit: u64,
) -> AppResult<Snapshot> {
    if sudo {
        if endpoint_id == LOCAL {
            return Err(AppError::coded("invalid", "sudo is for remote files"));
        }
        read_sudo(state, endpoint_id, path, limit, None).await
    } else {
        let (ep, _) = endpoint(state, endpoint_id).await?;
        read_sftp_limited(&ep, path, limit).await
    }
}

fn to_file(path: &str, snap: &Snapshot, sudo: bool, with_content: bool) -> EditorFile {
    let (content, reason) = match std::str::from_utf8(&snap.bytes) {
        Ok(t) => (t.to_string(), None),
        Err(_) => (
            String::from_utf8_lossy(&snap.bytes).into_owned(),
            Some("not_utf8".to_string()),
        ),
    };
    EditorFile {
        path: path.to_string(),
        line_ending: line_ending(&content).to_string(),
        content: if with_content { content } else { String::new() },
        size: snap.size,
        mtime: snap.mtime,
        hash: sha256(&snap.bytes),
        mode: snap.mode,
        read_only_reason: reason,
        sudo,
        destination: String::new(),
    }
}

/// The destination a file of this endpoint is read from or written to.
async fn destination_of(state: &Arc<AppState>, endpoint_id: &str) -> AppResult<String> {
    if endpoint_id == LOCAL {
        Ok(LOCAL.to_string())
    } else {
        remote::destination(state, endpoint_id).await
    }
}

/// Refuses to write when the host no longer points where the file was read.
async fn same_destination(
    state: &Arc<AppState>,
    endpoint_id: &str,
    expected: &str,
) -> AppResult<String> {
    let now = destination_of(state, endpoint_id).await?;
    if !expected.is_empty() && now != expected {
        return Err(AppError::coded(
            "host_changed",
            "the host points elsewhere now",
        ));
    }
    Ok(now)
}

/// Opens a file. Errors: `permission_denied` (offer sudo), `large_file`
/// (size in detail; retry with `allow_large`), `binary_file`, `not_found`.
#[tauri::command]
pub async fn editor_open(
    state: S<'_>,
    endpoint_id: String,
    path: String,
    sudo: bool,
    allow_large: bool,
) -> AppResult<EditorFile> {
    let st = state.inner().clone();
    st.vault().await?;
    let limit = if allow_large { MAX_FILE } else { LARGE_FILE };
    // The destination recorded is the one the content came from: taken with
    // the connection before reading and confirmed unchanged afterwards.
    let pinned = if endpoint_id == LOCAL {
        None
    } else {
        Some(crate::connect::connection(&st, &endpoint_id).await?)
    };
    let destination = destination_of(&st, &endpoint_id).await?;
    let snap = read_limited(&st, &endpoint_id, &path, sudo, limit).await?;
    if let Some(pinned) = &pinned
        && (!Arc::ptr_eq(
            pinned,
            &crate::connect::connection(&st, &endpoint_id).await?,
        ) || destination_of(&st, &endpoint_id).await? != destination)
    {
        return Err(AppError::coded("busy", "the host changed; try again"));
    }
    if looks_binary(&snap.bytes) {
        return Err(AppError::coded("binary_file", "the file looks binary"));
    }
    let mut file = to_file(&path, &snap, sudo, true);
    file.destination = destination;
    Ok(file)
}

/// The real file behind `path` (a symlink is edited through its target).
async fn resolve(ep: &Endpoint, path: &str) -> AppResult<String> {
    match ep {
        Endpoint::Local => Ok(tokio::fs::canonicalize(path).await?.display().to_string()),
        Endpoint::Remote { session, .. } => session
            .canonicalize(path)
            .await
            .map_err(|e| sftp_or_denied(e.into())),
    }
}

/// Owner (uid, gid) of a file, when the endpoint reports it.
async fn owner(ep: &Endpoint, path: &str) -> Option<(u32, u32)> {
    match ep {
        Endpoint::Local => {
            #[cfg(unix)]
            {
                use std::os::unix::fs::MetadataExt;
                let m = tokio::fs::metadata(path).await.ok()?;
                Some((m.uid(), m.gid()))
            }
            #[cfg(not(unix))]
            {
                None
            }
        }
        Endpoint::Remote { session, .. } => {
            let a = session.metadata(path).await.ok()?;
            Some((a.uid?, a.gid?))
        }
    }
}

/// Writes `bytes` to `path` through SFTP: a private temporary file in the
/// same folder gets the original mode and is renamed over `path` (atomic,
/// and a symlink at `path` is replaced, never followed). When `keep_owner`
/// and the new file would get another owner or group (a file of another
/// account in a shared folder), the file is rewritten in place instead, so
/// its owner stays.
async fn write_sftp(
    ep: &Endpoint,
    path: &str,
    bytes: &[u8],
    mode: Option<u32>,
    keep_owner: bool,
    original: Option<&[u8]>,
) -> AppResult<()> {
    // `original`: what the file held when compared; it must still hold it
    // right before being replaced.
    let unchanged = || async {
        match original {
            None => Ok(()),
            Some(prev) => match read_sftp(ep, path).await {
                Ok(now) if now.bytes == prev => Ok(()),
                Ok(_) => Err(AppError::coded("changed", "the file changed while saving")),
                Err(e) => Err(e),
            },
        }
    };
    // Windows has no Unix modes for local files.
    #[cfg(not(unix))]
    let mode = if ep.is_local() { None } else { mode };
    let dir = parent(ep, path).unwrap_or_else(|| ".".into());
    let tmp = join(
        ep,
        &dir,
        &format!(".{}.kiitos-{}.tmp", file_name(path), new_id()),
    );
    let result = async {
        #[cfg(unix)]
        let private = Some(0o600);
        #[cfg(not(unix))]
        let private = if ep.is_local() { None } else { Some(0o600) };
        let mut w = match ep.open_write_mode(&tmp, 0, private).await {
            Ok(w) => w,
            // The folder is not writable but the file may be: write it in place.
            Err(e) if keep_owner && permission_denied(&e) => {
                unchanged().await?;
                return write_in_place(ep, path, bytes, original).await;
            }
            Err(e) => return Err(sftp_or_denied(e)),
        };
        w.write_all(bytes).await?;
        w.shutdown().await?;
        drop(w);
        if keep_owner {
            let (old, new) = (owner(ep, path).await, owner(ep, &tmp).await);
            if old.is_some() && old != new {
                let _ = ep.remove(&tmp).await;
                unchanged().await?;
                return write_in_place(ep, path, bytes, original).await;
            }
        }
        if let Some(m) = mode {
            ep.chmod(&tmp, m).await.map_err(sftp_or_denied)?;
        }
        unchanged().await?;
        ep.replace(&tmp, path).await.map_err(sftp_or_denied)?;
        Ok::<_, AppError>(())
    }
    .await;
    if result.is_err() {
        let _ = ep.remove(&tmp).await;
    }
    result
}

/// The real file behind `path`: through SFTP, or as root when the folder is
/// protected and `sudo` (so a link and its target always share one lock).
async fn resolve_target(
    state: &Arc<AppState>,
    endpoint_id: &str,
    ep: &Endpoint,
    pinned: Option<&Arc<kiitos_ssh::SshConnection>>,
    path: &str,
    sudo: bool,
) -> AppResult<String> {
    match resolve(ep, path).await {
        Ok(t) => Ok(t),
        Err(_) if sudo => {
            let out = match pinned {
                Some(conn) => {
                    remote::run_on(
                        state,
                        endpoint_id,
                        conn,
                        &format!("readlink -f -- {}", sh_quote(path)),
                        true,
                        None,
                        64 * 1024,
                    )
                    .await?
                }
                None => return Err(AppError::coded("invalid", "sudo is for remote files")),
            };
            Ok(match out.stdout.trim() {
                t if out.exit_code == Some(0) && !t.is_empty() => t.to_string(),
                _ => path.to_string(),
            })
        }
        Err(e) => Err(e),
    }
}

/// Serializes writes to one file: keyed by endpoint and resolved path.
async fn file_lock(endpoint_id: &str, target: &str) -> tokio::sync::OwnedMutexGuard<()> {
    static LOCKS: std::sync::OnceLock<
        tokio::sync::Mutex<std::collections::HashMap<String, Arc<tokio::sync::Mutex<()>>>>,
    > = std::sync::OnceLock::new();
    let key = format!("{endpoint_id}\u{0}{target}");
    let lock = {
        let mut map = LOCKS.get_or_init(Default::default).lock().await;
        map.retain(|_, l| Arc::strong_count(l) > 1);
        map.entry(key).or_default().clone()
    };
    lock.lock_owned().await
}

/// Saves through sudo. The text goes to a private file in the user's home;
/// then, as root, in the folder of the real file (symlinks resolved):
/// `mktemp` files (created exclusively, so a planted name or link is never
/// written through) receive the backup and the new text with the original
/// owner and mode, and `mv` puts them in place (replacing a link at
/// `<file>.bak` instead of following it).
#[allow(clippy::too_many_arguments)]
async fn write_sudo(
    state: &Arc<AppState>,
    host_id: &str,
    ep: &Endpoint,
    pinned: &Arc<kiitos_ssh::SshConnection>,
    path: &str,
    bytes: &[u8],
    snap: &Snapshot,
    backup: bool,
) -> AppResult<bool> {
    let home = ep.home().await.map_err(sftp_err)?;
    let staging = join(ep, &home, &format!(".kiitos-edit-{}", new_id()));
    let upload = async {
        let mut w = ep
            .open_write_mode(&staging, 0, Some(0o600))
            .await
            .map_err(sftp_err)?;
        w.write_all(bytes).await?;
        w.shutdown().await?;
        Ok::<_, AppError>(())
    }
    .await;
    if let Err(e) = upload {
        let _ = ep.remove(&staging).await;
        return Err(e);
    }
    let cmd = sudo_save_script(
        path,
        &staging,
        snap.owner,
        snap.mode,
        backup,
        Some(&sha256(&snap.bytes)),
    );
    let out = remote::run_on(state, host_id, pinned, &cmd, true, None, 64 * 1024).await;
    let _ = ep.remove(&staging).await;
    let out = out?;
    if out.exit_code == Some(7) {
        return Err(AppError::coded("changed", "the file changed while saving"));
    }
    if out.exit_code != Some(0) {
        return Err(AppError::coded(
            "sudo_command",
            out.stderr.trim().to_string(),
        ));
    }
    // The file was replaced; whether the .bak copy could be published.
    Ok(backup && !out.stderr.contains("KIITOS_BAK_SKIPPED"))
}

/// Rewrites an existing file in place (keeps its inode, owner, group, ACLs
/// and attributes). Not atomic: on failure the previous text is put back
/// when known.
async fn write_in_place(
    ep: &Endpoint,
    path: &str,
    bytes: &[u8],
    original: Option<&[u8]>,
) -> AppResult<()> {
    let written = async {
        let mut w = ep.open_write(path, 0).await.map_err(sftp_or_denied)?;
        w.write_all(bytes).await?;
        w.shutdown().await?;
        Ok::<_, AppError>(())
    }
    .await;
    if written.is_err()
        && let Some(prev) = original
        && let Ok(mut w) = ep.open_write(path, 0).await
    {
        let _ = w.write_all(prev).await;
        let _ = w.shutdown().await;
    }
    written
}

/// The file changed since it was opened (and the save is not forced).
fn conflict_of(current: &Snapshot, expected_hash: &str, force: bool) -> Option<EditorConflict> {
    let hash = sha256(&current.bytes);
    (hash != expected_hash && !force).then(|| EditorConflict {
        content: String::from_utf8_lossy(&current.bytes).into_owned(),
        hash,
    })
}

/// Saves through SFTP: the `.bak` copy (0600; skipped when the folder does
/// not allow it), then the file itself. Returns the backup path and whether
/// it was made.
async fn save_sftp(
    ep: &Endpoint,
    target: &str,
    current: &Snapshot,
    content: &[u8],
    backup: bool,
) -> AppResult<(String, bool)> {
    let bak = format!("{target}.bak");
    // The copy is written to a temporary name first and becomes `.bak` only
    // after the file was replaced: a rejected save keeps the previous copy.
    let mut staged_bak = None;
    if backup {
        let dir = parent(ep, target).unwrap_or_else(|| ".".into());
        let tmp = join(
            ep,
            &dir,
            &format!(".{}.bak.kiitos-{}.tmp", file_name(target), new_id()),
        );
        // 0600: the copy belongs to the SSH user (and their group, which may
        // not be the one the original trusts); readable by that user.
        #[cfg(unix)]
        let private = Some(0o600);
        #[cfg(not(unix))]
        let private = if ep.is_local() { None } else { Some(0o600) };
        match ep.open_write_mode(&tmp, 0, private).await {
            Ok(mut w) => {
                let written = async {
                    w.write_all(&current.bytes).await?;
                    w.shutdown().await?;
                    Ok::<_, AppError>(())
                }
                .await;
                if let Err(e) = written {
                    let _ = ep.remove(&tmp).await;
                    return Err(e);
                }
                staged_bak = Some(tmp);
            }
            // A folder that only allows rewriting the file itself.
            Err(e) if permission_denied(&e) => {}
            Err(e) => return Err(sftp_or_denied(e)),
        }
    }
    if let Err(e) = write_sftp(
        ep,
        target,
        content,
        current.mode,
        true,
        Some(&current.bytes),
    )
    .await
    {
        if let Some(tmp) = &staged_bak {
            let _ = ep.remove(tmp).await;
        }
        return Err(e);
    }
    let made = match &staged_bak {
        Some(tmp) => match ep.replace(tmp, &bak).await {
            Ok(()) => true,
            Err(_) => {
                let _ = ep.remove(tmp).await;
                false
            }
        },
        None => false,
    };
    Ok((bak, made))
}

/// Root's part of a sudo save (see [`write_sudo`]).
fn sudo_save_script(
    path: &str,
    staging: &str,
    owner: Option<(u32, u32)>,
    mode: Option<u32>,
    backup: bool,
    expected_hash: Option<&str>,
) -> String {
    let mut cmd = format!(
        "set -e; N=; B=; trap 'rm -f -- \"$N\" \"$B\"' EXIT; \
         P=$(readlink -f -- {}); D=$(dirname -- \"$P\"); ",
        sh_quote(path)
    );
    let check = expected_hash
        .filter(|h| h.chars().all(|c| c.is_ascii_hexdigit()))
        .map(|h| {
            format!(
                "[ \"$(sha256sum < \"$P\" | cut -d' ' -f1)\" = {h} ] || {{ echo 'changed meanwhile' >&2; exit 7; }}; "
            )
        })
        .unwrap_or_default();
    // Checked before the copy too: a conflict keeps the previous .bak.
    cmd.push_str(&check);
    if backup {
        // The copy is prepared now and becomes `<file>.bak` only after the
        // file is replaced: a rejected save keeps the previous copy.
        cmd.push_str(
            "if [ -d \"$P.bak\" ] && [ ! -L \"$P.bak\" ]; then echo 'the .bak path is a folder' >&2; exit 5; fi; \
             B=$(mktemp -- \"$D/.kiitos-bak-XXXXXX\"); \
             cp --preserve=all -- \"$P\" \"$B\" 2>/dev/null || cp -p -- \"$P\" \"$B\"; ",
        );
    }
    cmd.push_str("N=$(mktemp -- \"$D/.kiitos-new-XXXXXX\"); ");
    // Every attribute of the original (owner, mode, ACLs, extended
    // attributes, SELinux label) with GNU cp; otherwise owner and mode.
    let mut fallback = String::new();
    if let Some((u, g)) = owner {
        fallback.push_str(&format!("chown {u}:{g} -- \"$N\"; "));
    }
    if let Some(m) = mode {
        fallback.push_str(&format!("chmod {m:o} -- \"$N\"; "));
    }
    cmd.push_str(&format!(
        "cp --attributes-only --preserve=all -- \"$P\" \"$N\" 2>/dev/null || {{ {fallback}:; }}; "
    ));
    cmd.push_str(&format!("cat -- {} > \"$N\"; ", sh_quote(staging)));
    // Last check before replacing: the file is still what was compared.
    cmd.push_str(&check);
    cmd.push_str("mv -f -- \"$N\" \"$P\"; N=; ");
    if backup {
        cmd.push_str(
            "{ [ ! -L \"$P.bak\" ] || rm -f -- \"$P.bak\"; } 2>/dev/null; \
             if mv -f -- \"$B\" \"$P.bak\" 2>/dev/null; then B=; else echo KIITOS_BAK_SKIPPED >&2; fi",
        );
    }
    cmd
}

/// Root's part of restoring the `.bak` copy (a `.bak` link is refused).
fn sudo_restore_script(path: &str, expected_hash: Option<&str>) -> String {
    let check = expected_hash
        .filter(|h| h.chars().all(|c| c.is_ascii_hexdigit()))
        .map(|h| {
            format!(
                "[ \"$(sha256sum < \"$P\" | cut -d' ' -f1)\" = {h} ] || {{ echo 'changed meanwhile' >&2; exit 7; }}; "
            )
        })
        .unwrap_or_default();
    format!(
        "set -e; N=; trap 'rm -f -- \"$N\"' EXIT; P=$(readlink -f -- {}); \
         [ -f \"$P.bak\" ] && [ ! -L \"$P.bak\" ] || {{ echo 'no backup' >&2; exit 4; }}; \
         N=$(mktemp -- \"$(dirname -- \"$P\")/.kiitos-new-XXXXXX\"); \
         cp --preserve=all -- \"$P.bak\" \"$N\" 2>/dev/null || cp -p -- \"$P.bak\" \"$N\"; \
         {check}mv -f -- \"$N\" \"$P\"; N=",
        sh_quote(path)
    )
}

/// Saves `content` (written exactly as given). When the file changed since
/// it was opened (`expected_hash`) nothing is written and the current text
/// comes back as a conflict, unless `force`. A symlink is saved through its
/// target and stays a link.
#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub async fn editor_save(
    state: S<'_>,
    endpoint_id: String,
    path: String,
    content: String,
    expected_hash: String,
    expected_destination: String,
    backup: bool,
    sudo: bool,
    force: bool,
) -> AppResult<SaveOutcome> {
    let st = state.inner().clone();
    st.vault().await?;
    if content.len() as u64 > MAX_FILE {
        return Err(AppError::coded("too_large", content.len().to_string()));
    }
    // The real file, resolved once: the check, the copy and the write all
    // use it even if a link is retargeted meanwhile.
    // One connection (and its SFTP endpoint) for resolving, checking and
    // writing: everything happens on the server the check ran against.
    let pinned = if endpoint_id == LOCAL {
        None
    } else {
        Some(crate::connect::connection(&st, &endpoint_id).await?)
    };
    let (ep, _) = endpoint(&st, &endpoint_id).await?;
    if let Some(pinned) = &pinned
        && !Arc::ptr_eq(
            pinned,
            &crate::connect::connection(&st, &endpoint_id).await?,
        )
    {
        return Err(AppError::coded("busy", "the host changed; try again"));
    }
    // Checked with the connection already fixed: it is this destination.
    let destination = same_destination(&st, &endpoint_id, &expected_destination).await?;
    let target = resolve_target(&st, &endpoint_id, &ep, pinned.as_ref(), &path, sudo).await?;
    // One save at a time per real file (a link and its target are the same).
    let _turn = file_lock(&endpoint_id, &target).await;
    let current = if sudo {
        let conn = pinned
            .as_ref()
            .ok_or_else(|| AppError::coded("invalid", "sudo is for remote files"))?;
        read_sudo(&st, &endpoint_id, &target, MAX_FILE, Some(conn)).await?
    } else {
        read_sftp(&ep, &target).await?
    };
    if let Some(conflict) = conflict_of(&current, &expected_hash, force) {
        return Ok(SaveOutcome {
            conflict: Some(conflict),
            saved: None,
            backup_path: None,
            backup_skipped: false,
        });
    }
    if let Some(pinned) = &pinned
        && !Arc::ptr_eq(
            pinned,
            &crate::connect::connection(&st, &endpoint_id).await?,
        )
    {
        return Err(AppError::coded("busy", "the host changed; try again"));
    }
    let result = async {
        if sudo {
            let conn = pinned
                .as_ref()
                .ok_or_else(|| AppError::coded("invalid", "sudo is for remote files"))?;
            write_sudo(
                &st,
                &endpoint_id,
                &ep,
                conn,
                &target,
                content.as_bytes(),
                &current,
                backup,
            )
            .await
            .map(|made| (format!("{target}.bak"), made))
        } else {
            save_sftp(&ep, &target, &current, content.as_bytes(), backup).await
        }
    }
    .await;
    if endpoint_id != LOCAL {
        let outcome = result.as_ref().map(|_| ()).map_err(ToString::to_string);
        record(&st, &endpoint_id, "editor", "save", &path, &outcome).await;
    }
    if let Err(AppError::Coded("changed", _)) = &result {
        let now = if sudo {
            match &pinned {
                Some(conn) => read_sudo(&st, &endpoint_id, &target, MAX_FILE, Some(conn)).await?,
                None => return Err(AppError::coded("invalid", "sudo is for remote files")),
            }
        } else {
            read_sftp(&ep, &target).await?
        };
        return Ok(SaveOutcome {
            conflict: conflict_of(&now, "", false),
            saved: None,
            backup_path: None,
            backup_skipped: false,
        });
    }
    let (bak, made) = result?;
    // Saved. Fresh metadata is welcome but not required: if the read fails
    // (lock, lost connection), answer with what was written.
    let reread = if sudo {
        match &pinned {
            Some(conn) => read_sudo(&st, &endpoint_id, &target, MAX_FILE, Some(conn)).await,
            None => Err(AppError::coded("invalid", "sudo is for remote files")),
        }
    } else {
        read_sftp(&ep, &target).await
    };
    let written = Snapshot {
        size: content.len() as u64,
        bytes: content.as_bytes().to_vec(),
        mtime: None,
        mode: current.mode,
        owner: current.owner,
    };
    let mut saved = to_file(&path, &reread.unwrap_or(written), sudo, false);
    saved.destination = destination;
    // The baseline is what was written: a change made by someone else right
    // after it must show up as a conflict on the next save.
    saved.hash = sha256(content.as_bytes());
    Ok(SaveOutcome {
        conflict: None,
        saved: Some(saved),
        backup_path: made.then_some(bak),
        backup_skipped: backup && !made,
    })
}

/// Puts the `.bak` copy back (after a failed validation). A `.bak` that is
/// a symlink is refused.
#[tauri::command]
pub async fn editor_restore_backup(
    state: S<'_>,
    endpoint_id: String,
    path: String,
    sudo: bool,
    expected_hash: String,
    expected_destination: String,
) -> AppResult<EditorFile> {
    let st = state.inner().clone();
    st.vault().await?;
    // Same lock key as a save of this file.
    let pinned = if endpoint_id == LOCAL {
        None
    } else {
        Some(crate::connect::connection(&st, &endpoint_id).await?)
    };
    let (lock_ep, _) = endpoint(&st, &endpoint_id).await?;
    let destination = same_destination(&st, &endpoint_id, &expected_destination).await?;
    if let Some(pinned) = &pinned
        && !Arc::ptr_eq(
            pinned,
            &crate::connect::connection(&st, &endpoint_id).await?,
        )
    {
        return Err(AppError::coded("busy", "the host changed; try again"));
    }
    let target = resolve_target(&st, &endpoint_id, &lock_ep, pinned.as_ref(), &path, sudo).await?;
    let _turn = file_lock(&endpoint_id, &target).await;
    if let Some(pinned) = &pinned
        && !Arc::ptr_eq(
            pinned,
            &crate::connect::connection(&st, &endpoint_id).await?,
        )
    {
        return Err(AppError::coded("busy", "the host changed; try again"));
    }
    // The file must still be the one the editor knows (no external update
    // is overwritten by the old copy).
    let now = if sudo {
        let conn = pinned
            .as_ref()
            .ok_or_else(|| AppError::coded("invalid", "sudo is for remote files"))?;
        read_sudo(&st, &endpoint_id, &target, MAX_FILE, Some(conn)).await?
    } else {
        read_sftp(&lock_ep, &target).await?
    };
    if sha256(&now.bytes) != expected_hash {
        return Err(AppError::coded(
            "changed",
            "the file changed since it was saved",
        ));
    }
    let result = async {
        if sudo {
            let conn = pinned
                .as_ref()
                .ok_or_else(|| AppError::coded("invalid", "sudo is for remote files"))?;
            let cmd = sudo_restore_script(&target, Some(&expected_hash));
            let out = remote::run_on(&st, &endpoint_id, conn, &cmd, true, None, 64 * 1024).await?;
            if out.exit_code != Some(0) {
                return Err(AppError::coded(
                    match out.exit_code {
                        Some(4) => "not_found",
                        Some(7) => "changed",
                        _ => "sudo_command",
                    },
                    out.stderr.trim().to_string(),
                ));
            }
            Ok(())
        } else {
            // The endpoint and file the lock was taken for.
            let ep = &lock_ep;
            let bak = format!("{target}.bak");
            match ep.stat_nofollow(&bak).await.map_err(sftp_or_denied)? {
                Some(e) if e.kind == kiitos_sftp::EntryKind::File => {}
                _ => return Err(AppError::coded("not_found", "no backup copy")),
            }
            let snap = read_sftp(ep, &bak).await?;
            // The validated snapshot is the precondition (and the rollback).
            let before = Some(&now);
            // The file keeps its own mode (the copy is owner-only).
            let mode = ep
                .stat(&target)
                .await
                .map_err(sftp_or_denied)?
                .and_then(|e| e.mode)
                .or(snap.mode);
            write_sftp(
                ep,
                &target,
                &snap.bytes,
                mode,
                true,
                before.as_ref().map(|b| b.bytes.as_slice()),
            )
            .await
        }
    }
    .await;
    if endpoint_id != LOCAL {
        let outcome = result.as_ref().map(|_| ()).map_err(ToString::to_string);
        record(
            &st,
            &endpoint_id,
            "editor",
            "restore_backup",
            &path,
            &outcome,
        )
        .await;
    }
    result?;
    let snap = read_any(&st, &endpoint_id, &path, sudo).await?;
    let mut file = to_file(&path, &snap, sudo, true);
    file.destination = destination;
    Ok(file)
}

/// Runs the checker for a configuration file on its host.
#[tauri::command]
pub async fn editor_validate(
    state: S<'_>,
    endpoint_id: String,
    path: String,
    kind: ValidateKind,
    sudo: bool,
) -> AppResult<ValidationResult> {
    let st = state.inner().clone();
    st.vault().await?;
    if endpoint_id == LOCAL {
        return Err(AppError::coded(
            "invalid",
            "validation runs on remote hosts",
        ));
    }
    let (cmd, note, root) = validation_command(&path, kind, sudo);
    let out = remote::run(&st, &endpoint_id, &cmd, root, None).await?;
    let text = format!("{}{}", out.stdout, out.stderr).trim().to_string();
    Ok(ValidationResult {
        ok: out.exit_code == Some(0),
        output: match note {
            Some(n) => format!("{n}\n{text}"),
            None => text,
        },
    })
}

/// Command, an explanatory note and whether it runs as root. nginx and sshd
/// read keys and certificates only root can read: always through sudo.
fn validation_command(
    path: &str,
    kind: ValidateKind,
    sudo: bool,
) -> (String, Option<&'static str>, bool) {
    let p = sh_quote(path);
    match kind {
        // A main file is checked as such; a site or include is checked as
        // part of the configuration nginx loads (it may not include it).
        ValidateKind::Nginx if file_name(path) == "nginx.conf" => {
            (format!("nginx -t -c {p} 2>&1"), None, true)
        }
        ValidateKind::Nginx => (
            "nginx -t 2>&1".to_string(),
            Some(
                "nginx -t valida la configuración que nginx carga; este archivo cuenta solo si está incluido en ella.",
            ),
            true,
        ),
        ValidateKind::Sshd => (format!("sshd -t -f {p} 2>&1"), None, true),
        ValidateKind::Compose => (format!("docker compose -f {p} config -q 2>&1"), None, sudo),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_line_endings_and_binary() {
        assert_eq!(line_ending("a\nb\n"), "lf");
        assert_eq!(line_ending("a\r\nb\r\n"), "crlf");
        assert_eq!(line_ending("one line"), "lf");
        assert!(looks_binary(b"ELF\0\x01"));
        assert!(!looks_binary("señal ñ".as_bytes()));
        assert_eq!(
            sha256(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[tokio::test]
    async fn local_save_is_atomic_and_keeps_a_backup() {
        let dir = std::env::temp_dir().join(format!("kiitos-editor-test-{}", new_id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("app.conf").display().to_string();
        std::fs::write(&path, "old\n").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o640)).unwrap();
        }
        let ep = Endpoint::Local;
        let snap = read_sftp(&ep, &path).await.unwrap();
        write_sftp(
            &ep,
            &format!("{path}.bak"),
            &snap.bytes,
            snap.mode,
            false,
            None,
        )
        .await
        .unwrap();
        write_sftp(&ep, &path, b"new\n", snap.mode, true, Some(&snap.bytes))
            .await
            .unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "new\n");
        assert_eq!(
            std::fs::read_to_string(format!("{path}.bak")).unwrap(),
            "old\n"
        );
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let m = std::fs::metadata(&path).unwrap().permissions().mode() & 0o777;
            assert_eq!(m, 0o640);
        }
        let leftovers = std::fs::read_dir(&dir)
            .unwrap()
            .filter(|e| {
                e.as_ref()
                    .unwrap()
                    .file_name()
                    .to_string_lossy()
                    .ends_with(".tmp")
            })
            .count();
        assert_eq!(leftovers, 0);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The root scripts against a real sudo (scripts/test-integration.sh).
    #[tokio::test]
    #[ignore = "needs Docker (scripts/test-integration.sh)"]
    async fn sudo_scripts_follow_no_planted_links_and_keep_owner() {
        use kiitos_ssh::{AuthCredential, ConnectTarget, connect_chain};
        let addr = std::env::var("KIITOS_TEST_SSH").expect("KIITOS_TEST_SSH");
        let (h, p) = addr.rsplit_once(':').unwrap();
        let conn = connect_chain(
            vec![ConnectTarget {
                label: h.into(),
                address: h.into(),
                port: p.parse().unwrap(),
                username: "kiitos".into(),
                auth: AuthCredential::Password(zeroize::Zeroizing::new("kiitos-pass".into())),
                keepalive_secs: None,
                agent_forwarding: false,
                agent_path: None,
                connect_timeout: std::time::Duration::from_secs(15),
            }],
            std::sync::Arc::new(|_| Box::pin(async { true })),
        )
        .await
        .unwrap();
        let root = |cmd: String| {
            let conn = &conn;
            async move {
                let (mut out, mut err) = (Vec::new(), Vec::new());
                let code = conn
                    .exec_streaming(
                        &format!("sudo -k -S -p '' -- sh -c {}", sh_quote(&cmd)),
                        Some(b"kiitos-pass\n".to_vec()),
                        |d, e| {
                            if e {
                                err.extend_from_slice(d)
                            } else {
                                out.extend_from_slice(d)
                            }
                        },
                    )
                    .await
                    .unwrap();
                (
                    code,
                    String::from_utf8_lossy(&out).into_owned(),
                    String::from_utf8_lossy(&err).into_owned(),
                )
            }
        };
        // nginx-like layout: sites-enabled/app -> sites-available/app, owned
        // by a service account (uid 101), mode 640, and a planted .bak link
        // pointing at a file that must not be touched.
        let setup = "set -e; rm -rf /srv/t; mkdir -p /srv/t/avail /srv/t/enabled; \
            printf 'old\\n' > /srv/t/avail/app; chown 101:101 /srv/t/avail/app; chmod 640 /srv/t/avail/app; \
            ln -s /srv/t/avail/app /srv/t/enabled/app; printf 'precious\\n' > /srv/t/victim; \
            ln -s /srv/t/victim /srv/t/avail/app.bak; printf 'new\\n' > /tmp/kiitos-staging; chmod 644 /tmp/kiitos-staging";
        let (code, _, err) = root(setup.into()).await;
        assert_eq!(code, Some(0), "{err}");
        // A .bak link to a folder is replaced, never moved into.
        root("mkdir -p /srv/t/dir; ln -s /srv/t/dir /srv/t/avail/dirlink.bak; cp -p /srv/t/avail/app /srv/t/avail/dirlink".into()).await;
        let (code, _, err) = root(sudo_save_script(
            "/srv/t/avail/dirlink",
            "/tmp/kiitos-staging",
            None,
            None,
            true,
            None,
        ))
        .await;
        assert_eq!(code, Some(0), "{err}");
        let (_, out, _) = root("[ -L /srv/t/avail/dirlink.bak ] && echo link || cat /srv/t/avail/dirlink.bak; ls /srv/t/dir | wc -l".into()).await;
        assert_eq!(out.lines().collect::<Vec<_>>(), ["old", "0"], "{out}");

        // Reading through the link reports the target's metadata.
        let (code, out, err) = root(sudo_read_script("/srv/t/enabled/app", MAX_FILE)).await;
        assert_eq!(code, Some(0), "{err}");
        let mut lines = out.splitn(2, '\n');
        let head: Vec<&str> = lines.next().unwrap().split_whitespace().collect();
        assert_eq!(
            (head[0], head[2], head[3], head[4]),
            ("4", "640", "101", "101")
        );
        assert_eq!(lines.next().unwrap(), "b2xkCg==");
        // Over the limit: refused before reading (exit 6, size on stderr).
        let (code, out, err) = root(sudo_read_script("/srv/t/enabled/app", 2)).await;
        assert_eq!((code, out.as_str(), err.trim()), (Some(6), "", "4"));

        let script = sudo_save_script(
            "/srv/t/enabled/app",
            "/tmp/kiitos-staging",
            Some((101, 101)),
            Some(0o640),
            true,
            None,
        );
        let (code, _, err) = root(script).await;
        assert_eq!(code, Some(0), "{err}");
        let (_, out, _) = root(
            "cat /srv/t/avail/app; stat -c '%u:%g %a' /srv/t/avail/app; \
             [ -L /srv/t/enabled/app ] && echo link; cat /srv/t/victim; \
             [ -L /srv/t/avail/app.bak ] && echo bak-is-link || cat /srv/t/avail/app.bak; \
             ls -a /srv/t/avail | grep -c kiitos || true"
                .into(),
        )
        .await;
        assert_eq!(
            out.lines().collect::<Vec<_>>(),
            ["new", "101:101 640", "link", "precious", "old", "0"],
            "{out}"
        );

        // The file changed after it was compared: nothing is replaced.
        let (code, _, _) = root(sudo_save_script(
            "/srv/t/enabled/app",
            "/tmp/kiitos-staging",
            None,
            None,
            true,
            Some(&sha256(b"something else\n")),
        ))
        .await;
        assert_eq!(code, Some(7));
        let (_, out, _) =
            root("cat /srv/t/avail/app; cat /srv/t/avail/app.bak; ls -a /srv/t/avail | grep -c kiitos || true".into()).await;
        assert_eq!(
            out.lines().collect::<Vec<_>>(),
            ["new", "old", "0"],
            "{out}"
        );

        // Restore puts the .bak back; a .bak that is a link is refused.
        let (code, _, err) = root(sudo_restore_script("/srv/t/enabled/app", None)).await;
        assert_eq!(code, Some(0), "{err}");
        let (_, out, _) = root("cat /srv/t/avail/app".into()).await;
        assert_eq!(out.trim(), "old");
        root("rm /srv/t/avail/app.bak; ln -s /srv/t/victim /srv/t/avail/app.bak".into()).await;
        let (code, _, _) = root(sudo_restore_script("/srv/t/enabled/app", None)).await;
        assert_eq!(code, Some(4));
        root("rm -rf /srv/t /tmp/kiitos-staging".into()).await;
    }

    #[tokio::test]
    async fn save_checks_conflicts_and_keeps_a_backup() {
        let dir = std::env::temp_dir().join(format!("kiitos-save-test-{}", new_id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("site.conf").display().to_string();
        std::fs::write(&path, "v1\n").unwrap();
        let ep = Endpoint::Local;
        let opened = read_sftp(&ep, &path).await.unwrap();
        let hash = sha256(&opened.bytes);

        // Someone else changes the file: the stale save is a conflict.
        std::fs::write(&path, "v2 (other)\n").unwrap();
        let now = read_sftp(&ep, &path).await.unwrap();
        let conflict = conflict_of(&now, &hash, false).expect("conflict");
        assert_eq!(conflict.content, "v2 (other)\n");
        assert!(conflict_of(&now, &hash, true).is_none(), "force skips it");
        assert!(conflict_of(&now, &sha256(&now.bytes), false).is_none());

        // Forced save: the .bak holds what was there, the file the new text.
        let (bak, made) = save_sftp(&ep, &path, &now, b"v3\n", true).await.unwrap();
        assert!(made);
        assert_eq!(std::fs::read_to_string(&bak).unwrap(), "v2 (other)\n");
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "v3\n");

        // A folder that refuses new files: saved in place, without backup.
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::remove_file(&bak);
            std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o500)).unwrap();
            let before = read_sftp(&ep, &path).await.unwrap();
            let result = save_sftp(&ep, &path, &before, b"v4\n", true).await;
            std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700)).unwrap();
            // Root ignores folder permissions (CI containers): skip there.
            if std::fs::read_to_string(&path).unwrap() == "v4\n"
                && !std::path::Path::new(&bak).exists()
            {
                assert!(!result.unwrap().1, "no backup was made");
            }
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}
