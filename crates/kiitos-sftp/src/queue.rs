//! Transfer queue: copies files and folders between endpoints with
//! progress, pause/resume, cancellation, conflict handling and resume.

use std::collections::HashMap;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::time::Instant;

use serde::{Deserialize, Serialize};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::sync::{Mutex, Semaphore, watch};
use ts_rs::TS;

use crate::endpoint::{self, Endpoint, EntryKind};
use crate::{Result, SftpError};

const CHUNK: usize = 256 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum ConflictPolicy {
    Ask,
    Overwrite,
    Skip,
    Rename,
    OverwriteIfNewer,
    /// Continue a partial file when the destination is smaller.
    Resume,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum TransferState {
    Queued,
    Running,
    Paused,
    Done,
    Failed,
    Cancelled,
}

/// Progress of one transfer job (a file or a whole folder).
#[derive(Debug, Clone, Serialize, TS)]
#[ts(export)]
pub struct TransferEvent {
    pub id: String,
    pub name: String,
    pub source: String,
    pub destination: String,
    pub bytes_done: u64,
    pub bytes_total: u64,
    pub files_done: u32,
    pub files_total: u32,
    pub files_skipped: u32,
    pub speed_bps: f64,
    pub state: TransferState,
    pub error: Option<String>,
}

/// A conflict the user must decide on.
#[derive(Debug, Clone, Serialize, TS)]
#[ts(export)]
pub struct ConflictInfo {
    pub transfer_id: String,
    pub path: String,
    pub source_size: u64,
    pub source_mtime: Option<i64>,
    pub dest_size: u64,
    pub dest_mtime: Option<i64>,
}

#[derive(Debug, Clone, Copy, Deserialize, TS)]
#[ts(export)]
pub struct ConflictDecision {
    pub policy: ConflictPolicy,
    pub apply_to_all: bool,
}

pub type AskConflict = Arc<
    dyn Fn(ConflictInfo) -> Pin<Box<dyn Future<Output = Option<ConflictDecision>> + Send>>
        + Send
        + Sync,
>;
pub type Emit = Arc<dyn Fn(TransferEvent) + Send + Sync>;

pub struct TransferRequest {
    pub source: Endpoint,
    pub source_label: String,
    pub source_path: String,
    pub dest: Endpoint,
    pub dest_label: String,
    pub dest_dir: String,
    pub policy: ConflictPolicy,
    pub follow_symlinks: bool,
}

struct Control {
    pause: watch::Sender<bool>,
    cancel: watch::Sender<bool>,
}

pub struct TransferQueue {
    semaphore: Arc<Semaphore>,
    /// Destination paths being written by running jobs.
    reserved: Arc<std::sync::Mutex<std::collections::HashSet<String>>>,
    emit: Emit,
    ask: AskConflict,
    controls: Arc<Mutex<HashMap<String, Control>>>,
}

struct Job {
    ev: TransferEvent,
    started: Instant,
    last_emit: Instant,
    emit: Emit,
    pause: watch::Receiver<bool>,
    cancel: watch::Receiver<bool>,
    policy: ConflictPolicy,
    sticky: bool,
}

impl Job {
    fn push(&mut self, force: bool) {
        let now = Instant::now();
        if force || now.duration_since(self.last_emit).as_millis() >= 200 {
            let secs = now.duration_since(self.started).as_secs_f64().max(0.001);
            #[allow(clippy::cast_precision_loss)]
            {
                self.ev.speed_bps = self.ev.bytes_done as f64 / secs;
            }
            self.last_emit = now;
            (self.emit)(self.ev.clone());
        }
    }

    async fn checkpoint(&mut self) -> Result<()> {
        if *self.cancel.borrow() {
            return Err(SftpError::Cancelled);
        }
        if *self.pause.borrow() {
            self.ev.state = TransferState::Paused;
            self.push(true);
            while *self.pause.borrow() {
                if *self.cancel.borrow() {
                    return Err(SftpError::Cancelled);
                }
                tokio::select! {
                    _ = self.pause.changed() => {}
                    _ = self.cancel.changed() => {}
                }
            }
            self.ev.state = TransferState::Running;
            self.push(true);
        }
        Ok(())
    }
}

/// One file to copy: (source path, path relative to the destination root, size).
struct FileItem {
    src: String,
    rel: Vec<String>,
    size: u64,
    mtime: Option<i64>,
}

async fn walk(
    ep: &Endpoint,
    path: &str,
    rel: Vec<String>,
    follow: bool,
    files: &mut Vec<FileItem>,
    dirs: &mut Vec<Vec<String>>,
) -> Result<()> {
    let Some(e) = ep.stat(path).await? else {
        return Err(SftpError::Other(kiitos_i18n::t!(
            "sftp.missing",
            path = path
        )));
    };
    let is_dir =
        e.kind == EntryKind::Dir || (e.kind == EntryKind::Symlink && e.target_is_dir && follow);
    if is_dir {
        dirs.push(rel.clone());
        for child in ep.list(path).await? {
            if child.kind == EntryKind::Symlink && !follow {
                continue;
            }
            if !safe_name(&child.name) {
                tracing::warn!("skipping unsafe entry name {:?}", child.name);
                continue;
            }
            let mut r = rel.clone();
            r.push(child.name.clone());
            Box::pin(walk(ep, &child.path, r, follow, files, dirs)).await?;
        }
    } else if e.kind != EntryKind::Other {
        files.push(FileItem {
            src: path.to_string(),
            rel,
            size: e.size,
            mtime: e.mtime,
        });
    }
    Ok(())
}

/// A single path component: no separators, no `.`/`..`, no drive prefix.
pub(crate) fn safe_name(name: &str) -> bool {
    !name.is_empty()
        && name != "."
        && name != ".."
        && !name.contains(['/', '\\', '\0'])
        && !(name.len() >= 2 && name.as_bytes()[1] == b':')
}

#[cfg(unix)]
async fn local_same(a: &str, b: &str) -> bool {
    use std::os::unix::fs::MetadataExt;
    match (tokio::fs::metadata(a).await, tokio::fs::metadata(b).await) {
        (Ok(x), Ok(y)) => x.dev() == y.dev() && x.ino() == y.ino(),
        _ => false,
    }
}

#[cfg(not(unix))]
async fn local_same(a: &str, b: &str) -> bool {
    match (
        tokio::fs::canonicalize(a).await,
        tokio::fs::canonicalize(b).await,
    ) {
        (Ok(x), Ok(y)) => x == y,
        _ => false,
    }
}

/// True when both sides are the same file (copying it would truncate it).
async fn same_file(src: &Endpoint, sp: &str, dst: &Endpoint, dp: &str) -> bool {
    match (src, dst) {
        (Endpoint::Local, Endpoint::Local) => local_same(sp, dp).await,
        (Endpoint::Remote { session: a, .. }, Endpoint::Remote { session: b, .. })
            if std::sync::Arc::ptr_eq(a, b) =>
        {
            match (a.canonicalize(sp).await, a.canonicalize(dp).await) {
                (Ok(x), Ok(y)) => x == y,
                _ => sp == dp,
            }
        }
        _ => false,
    }
}

fn dest_path(ep: &Endpoint, root: &str, rel: &[String]) -> String {
    rel.iter()
        .fold(root.to_string(), |acc, part| endpoint::join(ep, &acc, part))
}

fn renamed(name: &str, n: u32) -> String {
    match name.rsplit_once('.') {
        Some((stem, ext)) if !stem.is_empty() => format!("{stem} ({n}).{ext}"),
        _ => format!("{name} ({n})"),
    }
}

impl TransferQueue {
    pub fn new(concurrency: usize, emit: Emit, ask: AskConflict) -> Self {
        Self {
            semaphore: Arc::new(Semaphore::new(concurrency.max(1))),
            reserved: Arc::default(),
            emit,
            ask,
            controls: Arc::default(),
        }
    }

    /// Queues a transfer and returns its id.
    pub async fn enqueue(&self, req: TransferRequest) -> String {
        let id = uuid_like();
        let (pause_tx, pause_rx) = watch::channel(false);
        let (cancel_tx, cancel_rx) = watch::channel(false);
        self.controls.lock().await.insert(
            id.clone(),
            Control {
                pause: pause_tx,
                cancel: cancel_tx,
            },
        );
        let name = endpoint::file_name(&req.source_path);
        let mut job = Job {
            ev: TransferEvent {
                id: id.clone(),
                name: name.clone(),
                source: format!("{}:{}", req.source_label, req.source_path),
                destination: format!(
                    "{}:{}",
                    req.dest_label,
                    endpoint::join(&req.dest, &req.dest_dir, &name)
                ),
                bytes_done: 0,
                bytes_total: 0,
                files_done: 0,
                files_total: 0,
                files_skipped: 0,
                speed_bps: 0.0,
                state: TransferState::Queued,
                error: None,
            },
            started: Instant::now(),
            last_emit: Instant::now(),
            emit: self.emit.clone(),
            pause: pause_rx,
            cancel: cancel_rx,
            policy: req.policy,
            sticky: req.policy != ConflictPolicy::Ask,
        };
        job.push(true);
        let (sem, ask, controls, reserved) = (
            self.semaphore.clone(),
            self.ask.clone(),
            self.controls.clone(),
            self.reserved.clone(),
        );
        tokio::spawn(async move {
            let _permit = sem.acquire_owned().await;
            job.started = Instant::now();
            job.ev.state = TransferState::Running;
            job.push(true);
            let res = run(&mut job, &req, &ask, &reserved).await;
            match res {
                Ok(()) => job.ev.state = TransferState::Done,
                Err(SftpError::Cancelled) => job.ev.state = TransferState::Cancelled,
                Err(e) => {
                    job.ev.state = TransferState::Failed;
                    job.ev.error = Some(e.to_string());
                }
            }
            job.push(true);
            controls.lock().await.remove(&job.ev.id);
        });
        id
    }

    pub async fn pause(&self, id: &str, paused: bool) {
        if let Some(c) = self.controls.lock().await.get(id) {
            let _ = c.pause.send(paused);
        }
    }

    pub async fn cancel(&self, id: &str) {
        if let Some(c) = self.controls.lock().await.get(id) {
            let _ = c.cancel.send(true);
        }
    }

    pub async fn pause_all(&self, paused: bool) {
        for c in self.controls.lock().await.values() {
            let _ = c.pause.send(paused);
        }
    }

    pub async fn active(&self) -> usize {
        self.controls.lock().await.len()
    }
}

fn uuid_like() -> String {
    use std::sync::atomic::{AtomicU64, Ordering};
    static N: AtomicU64 = AtomicU64::new(1);
    let t = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or_default();
    format!("t{t:x}-{}", N.fetch_add(1, Ordering::Relaxed))
}

type Reserved = Arc<std::sync::Mutex<std::collections::HashSet<String>>>;

/// Releases a reserved destination when dropped.
struct Reservation(Reserved, String);

impl Drop for Reservation {
    fn drop(&mut self) {
        if let Ok(mut r) = self.0.lock() {
            r.remove(&self.1);
        }
    }
}

fn reserve_key(ep: &Endpoint, path: &str) -> String {
    match ep {
        Endpoint::Local => format!("local:{path}"),
        // The session identifies the server connection; names may repeat.
        Endpoint::Remote { session, .. } => format!("{:p}:{path}", Arc::as_ptr(session)),
    }
}

fn is_reserved(reserved: &Reserved, key: &str) -> bool {
    reserved.lock().is_ok_and(|r| r.contains(key))
}

/// Reserves a destination; false if another transfer holds it.
fn try_reserve(reserved: &Reserved, key: &str) -> bool {
    reserved.lock().is_ok_and(|mut r| r.insert(key.to_string()))
}

async fn run(
    job: &mut Job,
    req: &TransferRequest,
    ask: &AskConflict,
    reserved: &Reserved,
) -> Result<()> {
    let mut files = Vec::new();
    let mut dirs = Vec::new();
    if !req.follow_symlinks
        && req
            .source
            .stat_nofollow(&req.source_path)
            .await?
            .is_some_and(|e| e.kind == EntryKind::Symlink)
    {
        return Err(SftpError::Other(kiitos_i18n::t!(
            "sftp.link",
            path = req.source_path
        )));
    }
    let root_name = endpoint::file_name(&req.source_path);
    if !safe_name(&root_name) {
        return Err(SftpError::Other(kiitos_i18n::t!(
            "sftp.name",
            name = root_name
        )));
    }
    walk(
        &req.source,
        &req.source_path,
        vec![root_name],
        req.follow_symlinks,
        &mut files,
        &mut dirs,
    )
    .await?;
    job.ev.files_total = u32::try_from(files.len()).unwrap_or(u32::MAX);
    job.ev.bytes_total = files.iter().map(|f| f.size).sum();
    job.push(true);
    // Folders are created first; their source modes are applied after the
    // files are copied (deepest first), so a read-only folder can be filled.
    let mut new_dirs: Vec<(String, u32)> = Vec::new();
    for d in &dirs {
        job.checkpoint().await?;
        let target = dest_path(&req.dest, &req.dest_dir, d);
        let existed = req.dest.stat(&target).await?.is_some();
        req.dest.mkdir_all(&target).await?;
        if !existed {
            // Owner-only until the copy finishes, then the source mode.
            let _ = req.dest.chmod(&target, 0o700).await;
            let source = d.iter().skip(1).fold(req.source_path.clone(), |acc, part| {
                endpoint::join(&req.source, &acc, part)
            });
            if let Some(mode) = req.source.stat(&source).await?.and_then(|e| e.mode) {
                new_dirs.push((target, mode));
            }
        }
    }
    for f in files {
        job.checkpoint().await?;
        let mut target = dest_path(&req.dest, &req.dest_dir, &f.rel);
        let mut offset = 0;
        let mut reserved_by_rename = false;
        let mut existing = req.dest.stat(&target).await?;
        if existing.is_none() && is_reserved(reserved, &reserve_key(&req.dest, &target)) {
            // Another transfer is writing it right now: treat it as a conflict.
            existing = Some(endpoint::Entry {
                name: endpoint::file_name(&target),
                path: target.clone(),
                kind: EntryKind::File,
                target_is_dir: false,
                size: 0,
                mtime: None,
                mode: None,
                hidden: false,
            });
        }
        if let Some(existing) = existing {
            let mut policy = job.policy;
            if policy == ConflictPolicy::Ask || !job.sticky {
                let info = ConflictInfo {
                    transfer_id: job.ev.id.clone(),
                    path: target.clone(),
                    source_size: f.size,
                    source_mtime: f.mtime,
                    dest_size: existing.size,
                    dest_mtime: existing.mtime,
                };
                let mut cancel = job.cancel.clone();
                let decision = tokio::select! {
                    d = ask(info) => d.ok_or(SftpError::Cancelled)?,
                    _ = async { while !*cancel.borrow() { if cancel.changed().await.is_err() { std::future::pending::<()>().await; } } } => {
                        return Err(SftpError::Cancelled);
                    }
                };
                policy = decision.policy;
                if decision.apply_to_all {
                    job.policy = policy;
                    job.sticky = true;
                }
            }
            match policy {
                ConflictPolicy::Skip | ConflictPolicy::Ask => {
                    job.ev.files_skipped += 1;
                    job.ev.bytes_total = job.ev.bytes_total.saturating_sub(f.size);
                    continue;
                }
                ConflictPolicy::OverwriteIfNewer => {
                    if f.mtime.unwrap_or(0) <= existing.mtime.unwrap_or(0) {
                        job.ev.files_skipped += 1;
                        job.ev.bytes_total = job.ev.bytes_total.saturating_sub(f.size);
                        continue;
                    }
                }
                ConflictPolicy::Rename => {
                    let parent = endpoint::parent(&req.dest, &target).unwrap_or_default();
                    let name = endpoint::file_name(&target);
                    let mut n = 1;
                    loop {
                        let candidate = endpoint::join(&req.dest, &parent, &renamed(&name, n));
                        if req.dest.stat(&candidate).await?.is_none()
                            && try_reserve(reserved, &reserve_key(&req.dest, &candidate))
                        {
                            reserved_by_rename = true;
                            target = candidate;
                            break;
                        }
                        n += 1;
                    }
                }
                ConflictPolicy::Resume => {
                    if existing.size < f.size {
                        offset = existing.size;
                    } else if existing.size == f.size {
                        job.ev.files_done += 1;
                        job.ev.bytes_done += f.size;
                        job.push(false);
                        continue;
                    }
                }
                ConflictPolicy::Overwrite => {}
            }
        }
        if same_file(&req.source, &f.src, &req.dest, &target).await {
            return Err(SftpError::Other(kiitos_i18n::t!(
                "sftp.same",
                path = target
            )));
        }
        let key = reserve_key(&req.dest, &target);
        // Rename candidates are reserved when chosen; others reserve here.
        let reserved_now = reserved_by_rename || try_reserve(reserved, &key);
        if !reserved_now {
            // Another transfer is writing the same file right now.
            job.ev.files_skipped += 1;
            job.ev.bytes_total = job.ev.bytes_total.saturating_sub(f.size);
            continue;
        }
        let _reservation = Reservation(reserved.clone(), key);
        copy_file(job, &req.source, &f.src, &req.dest, &target, offset).await?;
        job.ev.files_done += 1;
        job.push(false);
    }
    for (dir, mode) in new_dirs.iter().rev() {
        let _ = req.dest.chmod(dir, *mode).await;
    }
    Ok(())
}

async fn copy_file(
    job: &mut Job,
    src: &Endpoint,
    sp: &str,
    dst: &Endpoint,
    dp: &str,
    offset: u64,
) -> Result<()> {
    // New writes go to a temporary file renamed at the end, so the
    // destination (which may alias the source) is never truncated.
    let temp = if offset == 0 {
        let parent = endpoint::parent(dst, dp).unwrap_or_default();
        let name = format!(".{}.{}.kiitos-part", endpoint::file_name(dp), job.ev.id);
        Some(endpoint::join(dst, &parent, &name))
    } else {
        None
    };
    let write_to = temp.as_deref().unwrap_or(dp);
    let result = async {
        let mut reader = src.open_read(sp, offset).await?;
        // Temporary copies start owner-only; final permissions come later.
        let mode = temp.as_ref().map(|_| 0o600);
        let mut writer = dst.open_write_mode(write_to, offset, mode).await?;
        job.ev.bytes_done += offset;
        let mut buf = vec![0u8; CHUNK];
        loop {
            job.checkpoint().await?;
            let n = reader.read(&mut buf).await?;
            if n == 0 {
                break;
            }
            writer.write_all(&buf[..n]).await?;
            job.ev.bytes_done += n as u64;
            job.push(false);
        }
        writer.flush().await?;
        writer.shutdown().await?;
        drop(writer);
        if let Some(t) = &temp {
            // Keep the permissions of the file being replaced, or the source's.
            let mode = match dst.stat(dp).await? {
                Some(e) => e.mode,
                None => src.stat(sp).await?.and_then(|e| e.mode),
            };
            if let Some(m) = mode {
                let _ = dst.chmod(t, m).await;
            }
            dst.replace(t, dp).await?;
        }
        Ok(())
    }
    .await;
    if result.is_err()
        && let Some(t) = &temp
    {
        let _ = dst.remove(t).await;
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex as StdMutex;

    fn temp(name: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("kiitos-q-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    async fn wait_done(events: &Arc<StdMutex<Vec<TransferEvent>>>, id: &str) -> TransferEvent {
        for _ in 0..200 {
            if let Some(e) = events
                .lock()
                .unwrap()
                .iter()
                .rev()
                .find(|e| e.id == id)
                .cloned()
                && matches!(
                    e.state,
                    TransferState::Done | TransferState::Failed | TransferState::Cancelled
                )
            {
                return e;
            }
            tokio::time::sleep(std::time::Duration::from_millis(20)).await;
        }
        panic!("transfer did not finish");
    }

    #[tokio::test]
    async fn copies_folder_with_conflicts_and_resume() {
        let src = temp("src");
        let dst = temp("dst");
        std::fs::create_dir_all(src.join("app/sub")).unwrap();
        std::fs::write(src.join("app/a.txt"), vec![b'a'; 600_000]).unwrap();
        std::fs::write(src.join("app/sub/b.txt"), b"bbb").unwrap();
        let events = Arc::new(StdMutex::new(Vec::new()));
        let ev2 = events.clone();
        let emit: Emit = Arc::new(move |e| ev2.lock().unwrap().push(e));
        let asked = Arc::new(StdMutex::new(0));
        let asked2 = asked.clone();
        let ask: AskConflict = Arc::new(move |_| {
            *asked2.lock().unwrap() += 1;
            Box::pin(async {
                Some(ConflictDecision {
                    policy: ConflictPolicy::Rename,
                    apply_to_all: true,
                })
            })
        });
        let q = TransferQueue::new(2, emit, ask);
        let req = |policy| TransferRequest {
            source: Endpoint::Local,
            source_label: "local".into(),
            source_path: src.join("app").display().to_string(),
            dest: Endpoint::Local,
            dest_label: "local".into(),
            dest_dir: dst.display().to_string(),
            policy,
            follow_symlinks: false,
        };
        let id = q.enqueue(req(ConflictPolicy::Ask)).await;
        let done = wait_done(&events, &id).await;
        assert_eq!(done.state, TransferState::Done, "{done:?}");
        assert_eq!((done.files_done, done.bytes_done), (2, 600_003));
        assert_eq!(std::fs::read(dst.join("app/sub/b.txt")).unwrap(), b"bbb");

        // Second run: conflicts → renamed copies, asked once (apply to all).
        let id = q.enqueue(req(ConflictPolicy::Ask)).await;
        assert_eq!(wait_done(&events, &id).await.state, TransferState::Done);
        assert_eq!(*asked.lock().unwrap(), 1);
        assert!(dst.join("app/a (1).txt").exists());

        // Resume a truncated file.
        std::fs::write(dst.join("app/a.txt"), vec![b'a'; 1000]).unwrap();
        let id = q.enqueue(req(ConflictPolicy::Resume)).await;
        assert_eq!(wait_done(&events, &id).await.state, TransferState::Done);
        assert_eq!(
            std::fs::metadata(dst.join("app/a.txt")).unwrap().len(),
            600_000
        );

        // Skip everything.
        let id = q.enqueue(req(ConflictPolicy::Skip)).await;
        let e = wait_done(&events, &id).await;
        assert_eq!(e.files_skipped, 2);
        std::fs::remove_dir_all(&src).unwrap();
        std::fs::remove_dir_all(&dst).unwrap();
    }

    #[test]
    fn unsafe_names_are_rejected() {
        for bad in ["", ".", "..", "../x", "a/b", "a\\b", "C:evil", "x\0y"] {
            assert!(!safe_name(bad), "{bad:?}");
        }
        assert!(safe_name(".bashrc") && safe_name("a b.txt"));
    }

    #[tokio::test]
    async fn copying_onto_itself_fails_without_truncating() {
        let dir = temp("self");
        std::fs::write(dir.join("f.txt"), b"keep").unwrap();
        let events = Arc::new(StdMutex::new(Vec::new()));
        let ev2 = events.clone();
        let emit: Emit = Arc::new(move |e| ev2.lock().unwrap().push(e));
        let ask: AskConflict = Arc::new(|_| Box::pin(async { None }));
        let q = TransferQueue::new(1, emit, ask);
        let id = q
            .enqueue(TransferRequest {
                source: Endpoint::Local,
                source_label: "local".into(),
                source_path: dir.join("f.txt").display().to_string(),
                dest: Endpoint::Local,
                dest_label: "local".into(),
                dest_dir: dir.display().to_string(),
                policy: ConflictPolicy::Overwrite,
                follow_symlinks: false,
            })
            .await;
        assert_eq!(wait_done(&events, &id).await.state, TransferState::Failed);
        assert_eq!(std::fs::read(dir.join("f.txt")).unwrap(), b"keep");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[tokio::test]
    async fn cancel_interrupts_conflict_prompt() {
        let dir = temp("cancel");
        std::fs::create_dir_all(dir.join("dst")).unwrap();
        std::fs::write(dir.join("a.txt"), b"a").unwrap();
        std::fs::write(dir.join("dst/a.txt"), b"b").unwrap();
        let events = Arc::new(StdMutex::new(Vec::new()));
        let ev2 = events.clone();
        let emit: Emit = Arc::new(move |e| ev2.lock().unwrap().push(e));
        let ask: AskConflict = Arc::new(|_| Box::pin(std::future::pending()));
        let q = TransferQueue::new(1, emit, ask);
        let id = q
            .enqueue(TransferRequest {
                source: Endpoint::Local,
                source_label: "local".into(),
                source_path: dir.join("a.txt").display().to_string(),
                dest: Endpoint::Local,
                dest_label: "local".into(),
                dest_dir: dir.join("dst").display().to_string(),
                policy: ConflictPolicy::Ask,
                follow_symlinks: false,
            })
            .await;
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
        q.cancel(&id).await;
        assert_eq!(
            wait_done(&events, &id).await.state,
            TransferState::Cancelled
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn hard_links_and_symlink_roots_are_protected() {
        let dir = temp("links");
        std::fs::create_dir_all(dir.join("dst")).unwrap();
        std::fs::write(dir.join("a.txt"), b"data").unwrap();
        std::fs::hard_link(dir.join("a.txt"), dir.join("dst/a.txt")).unwrap();
        std::os::unix::fs::symlink(dir.join("a.txt"), dir.join("link.txt")).unwrap();
        let events = Arc::new(StdMutex::new(Vec::new()));
        let ev2 = events.clone();
        let emit: Emit = Arc::new(move |e| ev2.lock().unwrap().push(e));
        let ask: AskConflict = Arc::new(|_| Box::pin(async { None }));
        let q = TransferQueue::new(1, emit, ask);
        let req = |src: &str| TransferRequest {
            source: Endpoint::Local,
            source_label: "local".into(),
            source_path: dir.join(src).display().to_string(),
            dest: Endpoint::Local,
            dest_label: "local".into(),
            dest_dir: dir.join("dst").display().to_string(),
            policy: ConflictPolicy::Overwrite,
            follow_symlinks: false,
        };
        let id = q.enqueue(req("a.txt")).await;
        assert_eq!(wait_done(&events, &id).await.state, TransferState::Failed);
        assert_eq!(std::fs::read(dir.join("a.txt")).unwrap(), b"data");
        let id = q.enqueue(req("link.txt")).await;
        assert_eq!(wait_done(&events, &id).await.state, TransferState::Failed);
        assert!(!dir.join("dst/link.txt").exists());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn overwrite_keeps_destination_permissions() {
        use std::os::unix::fs::PermissionsExt;
        let dir = temp("perm");
        std::fs::create_dir_all(dir.join("dst")).unwrap();
        std::fs::write(dir.join("secret.env"), b"new").unwrap();
        std::fs::write(dir.join("dst/secret.env"), b"old").unwrap();
        std::fs::set_permissions(
            dir.join("dst/secret.env"),
            std::fs::Permissions::from_mode(0o600),
        )
        .unwrap();
        let events = Arc::new(StdMutex::new(Vec::new()));
        let ev2 = events.clone();
        let emit: Emit = Arc::new(move |e| ev2.lock().unwrap().push(e));
        let ask: AskConflict = Arc::new(|_| Box::pin(async { None }));
        let q = TransferQueue::new(1, emit, ask);
        let id = q
            .enqueue(TransferRequest {
                source: Endpoint::Local,
                source_label: "local".into(),
                source_path: dir.join("secret.env").display().to_string(),
                dest: Endpoint::Local,
                dest_label: "local".into(),
                dest_dir: dir.join("dst").display().to_string(),
                policy: ConflictPolicy::Overwrite,
                follow_symlinks: false,
            })
            .await;
        assert_eq!(wait_done(&events, &id).await.state, TransferState::Done);
        assert_eq!(std::fs::read(dir.join("dst/secret.env")).unwrap(), b"new");
        let mode = std::fs::metadata(dir.join("dst/secret.env"))
            .unwrap()
            .permissions()
            .mode()
            & 0o777;
        assert_eq!(mode, 0o600);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn read_only_and_private_folders() {
        use std::os::unix::fs::PermissionsExt;
        let dir = temp("dirmode");
        std::fs::create_dir_all(dir.join("src/ro")).unwrap();
        std::fs::create_dir_all(dir.join("dst")).unwrap();
        std::fs::write(dir.join("src/ro/f.txt"), b"x").unwrap();
        std::fs::set_permissions(dir.join("src/ro"), std::fs::Permissions::from_mode(0o500))
            .unwrap();
        std::fs::set_permissions(dir.join("src"), std::fs::Permissions::from_mode(0o700)).unwrap();
        let events = Arc::new(StdMutex::new(Vec::new()));
        let ev2 = events.clone();
        let emit: Emit = Arc::new(move |e| ev2.lock().unwrap().push(e));
        let ask: AskConflict = Arc::new(|_| Box::pin(async { None }));
        let q = TransferQueue::new(1, emit, ask);
        let id = q
            .enqueue(TransferRequest {
                source: Endpoint::Local,
                source_label: "local".into(),
                source_path: dir.join("src").display().to_string(),
                dest: Endpoint::Local,
                dest_label: "local".into(),
                dest_dir: dir.join("dst").display().to_string(),
                policy: ConflictPolicy::Overwrite,
                follow_symlinks: false,
            })
            .await;
        let done = wait_done(&events, &id).await;
        assert_eq!(done.state, TransferState::Done, "{done:?}");
        let mode = |p: &str| std::fs::metadata(dir.join(p)).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode("dst/src"), 0o700);
        assert_eq!(mode("dst/src/ro"), 0o500);
        assert_eq!(std::fs::read(dir.join("dst/src/ro/f.txt")).unwrap(), b"x");
        for p in ["src/ro", "dst/src/ro"] {
            std::fs::set_permissions(dir.join(p), std::fs::Permissions::from_mode(0o700)).unwrap();
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn rename_pattern() {
        assert_eq!(renamed("a.tar.gz", 2), "a.tar (2).gz");
        assert_eq!(renamed(".env", 1), ".env (1)");
        assert_eq!(renamed("README", 3), "README (3)");
    }
}
