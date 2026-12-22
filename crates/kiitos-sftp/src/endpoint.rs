//! One side of a file browser: the local disk or a remote SFTP session.

use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::sync::Arc;

use russh_sftp::client::SftpSession;
use russh_sftp::protocol::{FileAttributes, OpenFlags};
use serde::Serialize;
use tokio::io::{AsyncRead, AsyncSeekExt, AsyncWrite};
use ts_rs::TS;

use crate::Result;
#[cfg(not(unix))]
use crate::SftpError;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum EntryKind {
    File,
    Dir,
    Symlink,
    Other,
}

#[derive(Debug, Clone, Serialize, TS)]
#[ts(export)]
pub struct Entry {
    pub name: String,
    pub path: String,
    pub kind: EntryKind,
    /// For symlinks: whether the target is a directory.
    pub target_is_dir: bool,
    pub size: u64,
    /// Unix seconds.
    pub mtime: Option<i64>,
    /// Unix permission bits (e.g. 0o644), when known.
    pub mode: Option<u32>,
    pub hidden: bool,
}

pub type Reader = Pin<Box<dyn AsyncRead + Send + Unpin>>;
pub type Writer = Pin<Box<dyn AsyncWrite + Send + Unpin>>;

/// A browsable file system.
#[derive(Clone)]
pub enum Endpoint {
    Local,
    Remote {
        label: String,
        session: Arc<SftpSession>,
    },
}

impl std::fmt::Debug for Endpoint {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Endpoint::Local => f.write_str("Local"),
            Endpoint::Remote { label, .. } => write!(f, "Remote({label})"),
        }
    }
}

/// Joins paths with `/` for remote endpoints and the OS separator locally.
pub fn join(ep: &Endpoint, dir: &str, name: &str) -> String {
    match ep {
        Endpoint::Local => Path::new(dir).join(name).display().to_string(),
        Endpoint::Remote { .. } => {
            if dir.ends_with('/') {
                format!("{dir}{name}")
            } else {
                format!("{dir}/{name}")
            }
        }
    }
}

pub fn parent(ep: &Endpoint, path: &str) -> Option<String> {
    match ep {
        Endpoint::Local => Path::new(path).parent().map(|p| p.display().to_string()),
        Endpoint::Remote { .. } => {
            let trimmed = path.trim_end_matches('/');
            match trimmed.rfind('/') {
                Some(0) => Some("/".into()),
                Some(i) => Some(trimmed[..i].to_string()),
                None => None,
            }
        }
    }
}

pub fn file_name(path: &str) -> String {
    path.trim_end_matches(['/', '\\'])
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or(path)
        .to_string()
}

fn remote_kind(a: &FileAttributes) -> EntryKind {
    if a.is_symlink() {
        EntryKind::Symlink
    } else if a.is_dir() {
        EntryKind::Dir
    } else if a.is_regular() {
        EntryKind::File
    } else {
        EntryKind::Other
    }
}

#[cfg(unix)]
fn local_mode(m: &std::fs::Metadata) -> Option<u32> {
    use std::os::unix::fs::PermissionsExt;
    Some(m.permissions().mode() & 0o7777)
}

#[cfg(not(unix))]
fn local_mode(_: &std::fs::Metadata) -> Option<u32> {
    None
}

fn local_entry(path: PathBuf, sym: &std::fs::Metadata) -> Entry {
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let target = std::fs::metadata(&path).ok();
    let kind = if sym.file_type().is_symlink() {
        EntryKind::Symlink
    } else if sym.is_dir() {
        EntryKind::Dir
    } else if sym.is_file() {
        EntryKind::File
    } else {
        EntryKind::Other
    };
    let meta = target.as_ref().unwrap_or(sym);
    Entry {
        hidden: name.starts_with('.'),
        name,
        path: path.display().to_string(),
        kind,
        target_is_dir: target.as_ref().is_some_and(std::fs::Metadata::is_dir),
        size: if meta.is_dir() { 0 } else { meta.len() },
        mtime: meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .and_then(|d| i64::try_from(d.as_secs()).ok()),
        mode: local_mode(meta),
    }
}

impl Endpoint {
    pub fn is_local(&self) -> bool {
        matches!(self, Endpoint::Local)
    }

    /// Starting directory: the home directory.
    pub async fn home(&self) -> Result<String> {
        match self {
            Endpoint::Local => Ok(std::env::var_os("HOME")
                .or_else(|| std::env::var_os("USERPROFILE"))
                .map(|h| PathBuf::from(h).display().to_string())
                .unwrap_or_else(|| "/".into())),
            Endpoint::Remote { session, .. } => Ok(session.canonicalize(".").await?),
        }
    }

    pub async fn list(&self, dir: &str) -> Result<Vec<Entry>> {
        let mut out = Vec::new();
        match self {
            Endpoint::Local => {
                let mut rd = tokio::fs::read_dir(dir).await?;
                while let Some(e) = rd.next_entry().await? {
                    if let Ok(m) = tokio::fs::symlink_metadata(e.path()).await {
                        out.push(local_entry(e.path(), &m));
                    }
                }
            }
            Endpoint::Remote { session, .. } => {
                for e in session.read_dir(dir).await? {
                    let name = e.file_name();
                    if name == "." || name == ".." {
                        continue;
                    }
                    let a = e.metadata();
                    let path = join(self, dir, &name);
                    let kind = remote_kind(&a);
                    let target_is_dir = if kind == EntryKind::Symlink {
                        session
                            .metadata(path.clone())
                            .await
                            .map(|m| m.is_dir())
                            .unwrap_or(false)
                    } else {
                        kind == EntryKind::Dir
                    };
                    out.push(Entry {
                        hidden: name.starts_with('.'),
                        name,
                        path,
                        kind,
                        target_is_dir,
                        size: a.size.unwrap_or(0),
                        mtime: a.mtime.map(i64::from),
                        mode: a.permissions.map(|p| p & 0o7777),
                    });
                }
            }
        }
        out.sort_by(|a, b| {
            let ad = a.kind == EntryKind::Dir || a.target_is_dir;
            let bd = b.kind == EntryKind::Dir || b.target_is_dir;
            bd.cmp(&ad)
                .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
        });
        Ok(out)
    }

    /// Metadata of a path (following symlinks); `None` if it does not exist.
    pub async fn stat(&self, path: &str) -> Result<Option<Entry>> {
        match self {
            Endpoint::Local => match tokio::fs::symlink_metadata(path).await {
                Ok(m) => Ok(Some(local_entry(PathBuf::from(path), &m))),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
                Err(e) => Err(e.into()),
            },
            Endpoint::Remote { session, .. } => match session.metadata(path).await {
                Ok(a) => Ok(Some(Entry {
                    name: file_name(path),
                    path: path.to_string(),
                    kind: remote_kind(&a),
                    target_is_dir: a.is_dir(),
                    size: a.size.unwrap_or(0),
                    mtime: a.mtime.map(i64::from),
                    mode: a.permissions.map(|p| p & 0o7777),
                    hidden: file_name(path).starts_with('.'),
                })),
                Err(russh_sftp::client::error::Error::Status(s))
                    if s.status_code == russh_sftp::protocol::StatusCode::NoSuchFile =>
                {
                    Ok(None)
                }
                Err(e) => Err(e.into()),
            },
        }
    }

    pub async fn mkdir(&self, path: &str) -> Result<()> {
        match self {
            Endpoint::Local => Ok(tokio::fs::create_dir(path).await?),
            Endpoint::Remote { session, .. } => Ok(session.create_dir(path).await?),
        }
    }

    /// Creates a directory and missing parents.
    pub async fn mkdir_all(&self, path: &str) -> Result<()> {
        match self {
            Endpoint::Local => Ok(tokio::fs::create_dir_all(path).await?),
            Endpoint::Remote { .. } => {
                let mut stack = Vec::new();
                let mut cur = Some(path.to_string());
                while let Some(p) = cur {
                    if self.stat(&p).await?.is_some() {
                        break;
                    }
                    cur = parent(self, &p);
                    stack.push(p);
                }
                for p in stack.into_iter().rev() {
                    self.mkdir(&p).await?;
                }
                Ok(())
            }
        }
    }

    pub async fn rename(&self, from: &str, to: &str) -> Result<()> {
        match self {
            Endpoint::Local => Ok(tokio::fs::rename(from, to).await?),
            Endpoint::Remote { session, .. } => Ok(session.rename(from, to).await?),
        }
    }

    /// Moves `from` over `to`, replacing it (used to finish atomic writes).
    /// Without `posix-rename`, the old file is moved aside first and restored
    /// if the final rename fails, so a copy always survives.
    pub async fn replace(&self, from: &str, to: &str) -> Result<()> {
        match self {
            Endpoint::Local => Ok(tokio::fs::rename(from, to).await?),
            Endpoint::Remote { session, .. } => {
                if session.posix_rename(from, to).await? {
                    return Ok(());
                }
                if self.stat_nofollow(to).await?.is_none() {
                    return Ok(session.rename(from, to).await?);
                }
                let backup = format!("{to}.kiitos-old");
                session.rename(to, backup.as_str()).await?;
                match session.rename(from, to).await {
                    Ok(()) => {
                        let _ = session.remove_file(backup.as_str()).await;
                        Ok(())
                    }
                    Err(e) => {
                        let _ = session.rename(backup.as_str(), to).await;
                        Err(e.into())
                    }
                }
            }
        }
    }

    /// Deletes a file, symlink or directory (recursively).
    pub async fn remove(&self, path: &str) -> Result<()> {
        let Some(e) = self.stat_nofollow(path).await? else {
            return Ok(());
        };
        if e.kind == EntryKind::Dir {
            for child in self.list(path).await? {
                Box::pin(self.remove(&child.path)).await?;
            }
            match self {
                Endpoint::Local => tokio::fs::remove_dir(path).await?,
                Endpoint::Remote { session, .. } => session.remove_dir(path).await?,
            }
        } else {
            match self {
                Endpoint::Local => tokio::fs::remove_file(path).await?,
                Endpoint::Remote { session, .. } => session.remove_file(path).await?,
            }
        }
        Ok(())
    }

    /// Metadata without following a final symlink.
    pub async fn stat_nofollow(&self, path: &str) -> Result<Option<Entry>> {
        match self {
            Endpoint::Local => self.stat(path).await,
            Endpoint::Remote { session, .. } => match session.symlink_metadata(path).await {
                Ok(a) => Ok(Some(Entry {
                    name: file_name(path),
                    path: path.into(),
                    kind: remote_kind(&a),
                    target_is_dir: false,
                    size: a.size.unwrap_or(0),
                    mtime: a.mtime.map(i64::from),
                    mode: a.permissions,
                    hidden: false,
                })),
                Err(russh_sftp::client::error::Error::Status(st))
                    if st.status_code == russh_sftp::protocol::StatusCode::NoSuchFile =>
                {
                    Ok(None)
                }
                Err(e) => Err(e.into()),
            },
        }
    }

    pub async fn chmod(&self, path: &str, mode: u32) -> Result<()> {
        match self {
            #[cfg(unix)]
            Endpoint::Local => {
                use std::os::unix::fs::PermissionsExt;
                Ok(tokio::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).await?)
            }
            #[cfg(not(unix))]
            Endpoint::Local => Err(SftpError::Other(
                "chmod not supported on this system".into(),
            )),
            Endpoint::Remote { session, .. } => {
                let mut current = session.metadata(path).await?;
                let kind_bits = current.permissions.unwrap_or(0) & !0o7777;
                current.permissions = Some(kind_bits | (mode & 0o7777));
                let attrs = FileAttributes {
                    permissions: current.permissions,
                    ..FileAttributes::empty()
                };
                Ok(session.set_metadata(path, attrs).await?)
            }
        }
    }

    /// Opens a file for reading, positioned at `offset`.
    pub async fn open_read(&self, path: &str, offset: u64) -> Result<Reader> {
        match self {
            Endpoint::Local => {
                let mut f = tokio::fs::File::open(path).await?;
                if offset > 0 {
                    f.seek(std::io::SeekFrom::Start(offset)).await?;
                }
                Ok(Box::pin(f))
            }
            Endpoint::Remote { session, .. } => {
                let mut f = session.open(path).await?;
                if offset > 0 {
                    f.seek(std::io::SeekFrom::Start(offset)).await?;
                }
                Ok(Box::pin(f))
            }
        }
    }

    /// Opens a file for writing: truncating, or appending from `offset` to resume.
    pub async fn open_write(&self, path: &str, offset: u64) -> Result<Writer> {
        self.open_write_mode(path, offset, None).await
    }

    /// Like `open_write`; a new file is created with `mode` (e.g. 0o600 for
    /// temporary copies that may hold private data).
    pub async fn open_write_mode(
        &self,
        path: &str,
        offset: u64,
        mode: Option<u32>,
    ) -> Result<Writer> {
        match self {
            Endpoint::Local => {
                let mut opts = tokio::fs::OpenOptions::new();
                opts.write(true).create(true).truncate(offset == 0);
                #[cfg(unix)]
                if let Some(m) = mode {
                    opts.mode(m);
                }
                #[cfg(not(unix))]
                let _ = mode;
                let mut f = opts.open(path).await?;
                if offset > 0 {
                    f.seek(std::io::SeekFrom::Start(offset)).await?;
                }
                Ok(Box::pin(f))
            }
            Endpoint::Remote { session, .. } => {
                let flags = if offset == 0 {
                    OpenFlags::CREATE | OpenFlags::TRUNCATE | OpenFlags::WRITE
                } else {
                    OpenFlags::CREATE | OpenFlags::WRITE
                };
                let attrs = FileAttributes {
                    permissions: mode,
                    ..FileAttributes::empty()
                };
                let mut f = session
                    .open_with_flags_and_attributes(path, flags, attrs)
                    .await?;
                if offset > 0 {
                    f.seek(std::io::SeekFrom::Start(offset)).await?;
                }
                Ok(Box::pin(f))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn local_endpoint_operations() {
        let dir = std::env::temp_dir().join(format!("kiitos-sftp-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let ep = Endpoint::Local;
        let base = dir.display().to_string();
        ep.mkdir_all(&join(&ep, &base, "a/b")).await.unwrap();
        tokio::fs::write(dir.join("a/b/f.txt"), b"hello")
            .await
            .unwrap();
        tokio::fs::write(dir.join(".hidden"), b"").await.unwrap();
        let list = ep.list(&base).await.unwrap();
        assert_eq!(list[0].name, "a");
        assert!(list.iter().any(|e| e.hidden));
        let f = join(&ep, &join(&ep, &base, "a/b"), "f.txt");
        assert_eq!(ep.stat(&f).await.unwrap().unwrap().size, 5);
        ep.rename(&f, &join(&ep, &base, "g.txt")).await.unwrap();
        assert!(ep.stat(&f).await.unwrap().is_none());
        ep.remove(&join(&ep, &base, "a")).await.unwrap();
        assert!(ep.stat(&join(&ep, &base, "a")).await.unwrap().is_none());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn remote_path_helpers() {
        let ep = Endpoint::Local;
        assert_eq!(file_name("/var/www/app/"), "app");
        assert_eq!(file_name("C:\\data\\x.txt"), "x.txt");
        let _ = ep;
    }
}
