//! Encrypted vault backups (`.kiitosbak`): create, preview and restore.
//! See `docs/adr/0009-respaldo-cifrado.md`.

use std::path::PathBuf;
use std::sync::Arc;

use kiitos_core::backup::{self, MergeReport, RestorePreview};
use kiitos_core::{Db, new_id, now_ms};
use kiitos_vault::{KdfParams, UnlockedVault};
use serde::{Deserialize, Serialize};
use tauri::State;
use ts_rs::TS;
use zeroize::Zeroizing;

use crate::commands::portable::{pick_open, pick_save};
use crate::error::{AppError, AppResult};
use crate::paths;
use crate::settings::{self, AppSettings};
use crate::state::AppState;

type S<'a> = State<'a, Arc<AppState>>;

/// Minimum length of a backup password (ADR 0009).
pub const MIN_BACKUP_PASSWORD: usize = 12;
/// Same rule as the master password in `vault_create`.
const MIN_MASTER_PASSWORD: usize = 8;
const MAX_BACKUP_BYTES: u64 = 1024 * 1024 * 1024;
const EXTENSION: &str = "kiitosbak";

/// A decrypted backup on disk (private temporary database) plus its key.
pub struct PendingRestore {
    pub path: PathBuf,
    pub vault: UnlockedVault,
}

impl Drop for PendingRestore {
    fn drop(&mut self) {
        backup::remove_db_files(&self.path);
    }
}

#[derive(Debug, Clone, Copy, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum RestoreMode {
    Replace,
    Merge,
}

#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct RestoreOutcome {
    /// The app restarts to load the replaced vault.
    pub restart: bool,
    pub merge: Option<MergeReport>,
}

fn data_dir() -> AppResult<PathBuf> {
    let dir = paths::dirs().data;
    std::fs::create_dir_all(&dir)?;
    Ok(dir)
}

async fn blocking<T: Send + 'static>(
    f: impl FnOnce() -> Result<T, kiitos_core::CoreError> + Send + 'static,
) -> AppResult<T> {
    tokio::task::spawn_blocking(f)
        .await
        .map_err(|e| AppError::coded("invalid", e.to_string()))?
        .map_err(Into::into)
}

/// Creates a backup protected by `password` and saves it where the user chooses.
#[tauri::command]
pub async fn backup_create(
    state: S<'_>,
    app: tauri::AppHandle,
    password: String,
) -> AppResult<Option<String>> {
    let password = Zeroizing::new(password);
    if password.chars().count() < MIN_BACKUP_PASSWORD {
        return Err(AppError::coded(
            "weak_password",
            "backup password too short",
        ));
    }
    // Fail early when locked; the key itself is taken after the dialog, so
    // locking while it is open stops the backup.
    state.vault().await?;
    let date = kiitos_core::date_ymd(now_ms());
    let Some(path) = pick_save(
        &app,
        &format!("kiitos-respaldo-{date}.{EXTENSION}"),
        "Respaldo de Kiitos",
        &[EXTENSION],
    )
    .await
    else {
        return Ok(None);
    };
    let vault = state.vault().await?;
    let bytes = state
        .db
        .create_backup(
            &vault,
            password.as_bytes(),
            KdfParams::default(),
            &state.app_version,
            &data_dir()?,
        )
        .await?;
    // Same limit as restoring, so every backup written can be read back.
    if bytes.len() as u64 > MAX_BACKUP_BYTES {
        return Err(AppError::coded("too_large", "backup too large"));
    }
    let target = path.clone();
    tokio::task::spawn_blocking(move || backup::write_private(&target, &bytes))
        .await
        .map_err(|e| AppError::coded("io", e.to_string()))??;
    Ok(Some(path.display().to_string()))
}

/// Lets the user choose a backup file; returns its name.
#[tauri::command]
pub async fn backup_pick(state: S<'_>, app: tauri::AppHandle) -> AppResult<Option<String>> {
    let Some(path) = pick_open(&app, "Respaldo de Kiitos", &[EXTENSION]).await else {
        return Ok(None);
    };
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let mut file = state.backup_file.lock().await;
    *state.pending_restore.lock().await = None;
    *file = Some(path);
    Ok(Some(name))
}

/// Decrypts the chosen backup and compares it with the current vault.
#[tauri::command]
pub async fn backup_unlock(state: S<'_>, password: String) -> AppResult<RestorePreview> {
    let password = Zeroizing::new(password);
    let path = state
        .backup_file
        .lock()
        .await
        .clone()
        .ok_or_else(|| AppError::coded("not_found", "no backup file chosen"))?;
    if tokio::fs::metadata(&path).await?.len() > MAX_BACKUP_BYTES {
        return Err(AppError::coded("too_large", "backup too large"));
    }
    let bytes = tokio::fs::read(&path).await?;
    let opened = blocking(move || backup::open_backup(&bytes, password.as_bytes())).await?;
    let tmp = data_dir()?.join(format!(".kiitos-restore-{}.db", new_id()));
    let pending = PendingRestore {
        path: tmp.clone(),
        vault: opened.vault,
    };
    let db_bytes = opened.db;
    let target = tmp.clone();
    tokio::task::spawn_blocking(move || backup::write_private(&target, &db_bytes))
        .await
        .map_err(|e| AppError::coded("io", e.to_string()))??;
    // Brings an older backup up to this version's schema.
    let restored = Db::open(&tmp).await?;
    restored.pool().close().await;
    let preview = state.db.restore_preview(&tmp, opened.info).await?;
    // Cancelled or locked while decrypting: drop the copy instead of keeping
    // it. The file lock is held while publishing (same order as `lock`).
    let file = state.backup_file.lock().await;
    if file.as_deref() != Some(path.as_path()) {
        return Err(AppError::coded("cancelled", "restore cancelled"));
    }
    *state.pending_restore.lock().await = Some(pending);
    drop(file);
    Ok(preview)
}

/// Restores the decrypted backup. `replace` needs the master password: the
/// current one when a vault exists (it keeps protecting the restored data),
/// or a new one on a fresh install. `merge` needs an unlocked vault.
///
/// A failure before anything is written keeps the decrypted backup, so the
/// user can try again from the same preview.
#[tauri::command]
pub async fn backup_restore(
    state: S<'_>,
    app: tauri::AppHandle,
    mode: RestoreMode,
    master_password: Option<String>,
) -> AppResult<RestoreOutcome> {
    let pending = state
        .pending_restore
        .lock()
        .await
        .take()
        .ok_or_else(|| AppError::coded("not_found", "no backup ready to restore"))?;
    let result = match mode {
        RestoreMode::Merge => merge(&state, &pending).await,
        // Replacing restarts the app: unsaved editor text would be lost (the
        // preview stays available to retry after saving).
        RestoreMode::Replace if state.unsaved.load(std::sync::atomic::Ordering::SeqCst) => Err(
            AppError::coded("unsaved_changes", "save or discard the open changes first"),
        ),
        RestoreMode::Replace => {
            let master = Zeroizing::new(master_password.unwrap_or_default());
            replace(&state, &pending, &master).await
        }
    };
    match result {
        Err(e) => {
            // Nothing was committed: keep the preview usable, unless the
            // restore was cancelled or the vault locked meanwhile (both
            // clear the chosen file).
            let file = state.backup_file.lock().await;
            if file.is_some() {
                let mut slot = state.pending_restore.lock().await;
                if slot.is_none() {
                    *slot = Some(pending);
                }
            }
            drop(file);
            Err(e)
        }
        Ok(outcome) => {
            drop(pending);
            *state.backup_file.lock().await = None;
            if outcome.restart {
                tauri::async_runtime::spawn(async move {
                    tokio::time::sleep(std::time::Duration::from_millis(600)).await;
                    app.restart();
                });
            }
            Ok(outcome)
        }
    }
}

async fn merge(state: &AppState, pending: &PendingRestore) -> AppResult<RestoreOutcome> {
    let dst = state.vault().await?;
    // One transaction: an error leaves the vault untouched.
    let report = state
        .db
        .restore_merge(&pending.path, &pending.vault, &dst)
        .await?;
    Ok(RestoreOutcome {
        restart: false,
        merge: Some(report),
    })
}

async fn replace(
    state: &AppState,
    pending: &PendingRestore,
    master: &Zeroizing<String>,
) -> AppResult<RestoreOutcome> {
    let current = state.db.vault_meta().await?;
    let kdf = match &current {
        Some(meta) => {
            let (kdf, meta, pw) = (meta.kdf, meta.clone(), master.clone());
            let ok = tokio::task::spawn_blocking(move || {
                UnlockedVault::verify_password(&meta, pw.as_bytes())
            })
            .await
            .map_err(|e| AppError::coded("invalid", e.to_string()))?;
            if !ok {
                return Err(AppError::coded("wrong_password", "wrong master password"));
            }
            kdf
        }
        None => {
            if master.chars().count() < MIN_MASTER_PASSWORD {
                return Err(AppError::coded(
                    "weak_password",
                    "master password too short",
                ));
            }
            KdfParams::default()
        }
    };
    // Argon2id is CPU-bound; keep the async workers free meanwhile.
    let new_meta = tokio::task::block_in_place(|| pending.vault.rewrap(master.as_bytes(), kdf))
        .map_err(kiitos_core::CoreError::from)?;
    // The switch happens on the next start, before any command, session or
    // background task can touch the database (see `apply_pending_restore`).
    let dir = data_dir()?;
    let staged = PendingFiles::in_dir(&dir);
    staged.clear();
    std::fs::rename(&pending.path, &staged.db)?;
    let marker = Marker {
        meta: new_meta,
        device: state.settings().await,
    };
    let json = serde_json::to_vec(&marker).map_err(|e| AppError::coded("json", e.to_string()))?;
    if let Err(e) = backup::write_private(&staged.marker, &json) {
        // Put the decrypted copy back so the same preview can be retried.
        let _ = std::fs::rename(&staged.db, &pending.path);
        staged.clear();
        return Err(e.into());
    }
    // The keyring entry follows the old vault salt.
    state.forget_dek().await;
    state.lock().await;
    Ok(RestoreOutcome {
        restart: true,
        merge: None,
    })
}

/// A replace waiting for the next start.
#[derive(Serialize, Deserialize)]
struct Marker {
    /// The backup's data key wrapped with the chosen master password.
    meta: kiitos_vault::VaultMeta,
    /// Settings of this computer, kept over the restored ones.
    device: AppSettings,
}

struct PendingFiles {
    db: PathBuf,
    marker: PathBuf,
}

impl PendingFiles {
    fn in_dir(dir: &std::path::Path) -> Self {
        Self {
            db: dir.join(".restore-pending.db"),
            marker: dir.join(".restore-pending.json"),
        }
    }

    fn clear(&self) {
        let _ = std::fs::remove_file(&self.marker);
        backup::remove_db_files(&self.db);
    }
}

/// Applies a replace staged by `backup_restore`, at startup, before the app
/// state exists. The current database is copied to `backups/` first. On
/// failure the current database stays as it was; either way the staged files
/// are removed so a broken restore cannot loop.
pub async fn apply_pending_restore(db: &Db, data: &std::path::Path) -> Option<String> {
    // Temporary copies left by a crash while previewing or creating.
    if let Ok(entries) = std::fs::read_dir(data) {
        for e in entries.flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            if name.starts_with(".kiitos-restore-") || name.starts_with(".kiitos-backup-") {
                let _ = std::fs::remove_file(e.path());
            }
        }
    }
    let staged = PendingFiles::in_dir(data);
    if !staged.marker.exists() {
        // A database without its marker is a leftover of an interrupted stage.
        backup::remove_db_files(&staged.db);
        return None;
    }
    let result = async {
        let marker: Marker = serde_json::from_slice(&std::fs::read(&staged.marker)?)
            .map_err(|e| AppError::coded("json", e.to_string()))?;
        if db.vault_meta().await?.is_some() {
            let dir = data.join("backups");
            std::fs::create_dir_all(&dir)?;
            restrict_dir(&dir);
            let stamp = kiitos_core::rfc3339(now_ms()).replace(':', "-");
            db.copy_to(&dir.join(format!("antes-de-restaurar-{stamp}.db")))
                .await?;
        }
        db.restore_replace(&staged.db, &marker.meta).await?;
        // Committed. Settings of this computer are kept (best effort).
        let mut restored: AppSettings = db
            .setting(settings::KEY)
            .await
            .ok()
            .flatten()
            .unwrap_or_else(|| marker.device.clone());
        restored.remember_on_device = false;
        restored.start_with_system = marker.device.start_with_system;
        restored.close_to_tray = marker.device.close_to_tray;
        restored.agent_path = marker.device.agent_path.clone();
        restored.onboarding_done = true;
        if let Err(e) = db.set_setting(settings::KEY, &restored).await {
            tracing::warn!("restore: could not adjust the restored settings: {e}");
        }
        Ok::<_, AppError>(())
    }
    .await;
    staged.clear();
    match result {
        Ok(()) => {
            tracing::info!("restore: vault replaced from a backup");
            None
        }
        Err(e) => {
            tracing::error!("restore: could not apply the staged backup: {e}");
            Some(e.to_string())
        }
    }
}

/// Forgets the chosen file and deletes the decrypted copy.
#[tauri::command]
pub async fn backup_cancel(state: S<'_>) -> AppResult<()> {
    let mut file = state.backup_file.lock().await;
    *state.pending_restore.lock().await = None;
    *file = None;
    Ok(())
}

#[cfg(unix)]
fn restrict_dir(path: &std::path::Path) {
    use std::os::unix::fs::PermissionsExt;
    let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o700));
}

#[cfg(not(unix))]
fn restrict_dir(_path: &std::path::Path) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test(flavor = "multi_thread")]
    async fn staged_replace_is_applied_at_start() {
        let dir = std::env::temp_dir().join(format!("kiitos-restore-test-{}", new_id()));
        std::fs::create_dir_all(&dir).unwrap();
        let kdf = KdfParams::insecure_for_tests();

        // The backup comes from another vault with one secret.
        let src = Db::open(&dir.join("src.db")).await.unwrap();
        let vs = src.create_vault(b"old-master", kdf).await.unwrap();
        let secret = src
            .put_secret(&vs, kiitos_core::secrets::kind::PASSWORD, b"pw-web")
            .await
            .unwrap();
        let bytes = src
            .create_backup(&vs, b"backup-password", kdf, "test", &dir)
            .await
            .unwrap();
        let opened = backup::open_backup(&bytes, b"backup-password").unwrap();

        // The current vault, with other data.
        let db = Db::open(&dir.join("kiitos.db")).await.unwrap();
        db.create_vault(b"current-master", kdf).await.unwrap();

        // Stage it the way `replace` does.
        let staged = PendingFiles::in_dir(&dir);
        backup::write_private(&staged.db, &opened.db).unwrap();
        drop(Db::open(&staged.db).await.unwrap());
        let device = AppSettings {
            close_to_tray: true,
            ..Default::default()
        };
        let marker = Marker {
            meta: opened.vault.rewrap(b"current-master", kdf).unwrap(),
            device,
        };
        backup::write_private(&staged.marker, &serde_json::to_vec(&marker).unwrap()).unwrap();

        assert!(apply_pending_restore(&db, &dir).await.is_none());
        assert!(!staged.marker.exists() && !staged.db.exists());
        let v = db.unlock_vault(b"current-master").await.unwrap();
        assert_eq!(
            db.get_secret(&v, &secret).await.unwrap().as_slice(),
            b"pw-web"
        );
        let s: AppSettings = db.setting(settings::KEY).await.unwrap().unwrap();
        assert!(s.close_to_tray && s.onboarding_done && !s.remember_on_device);
        let copies = std::fs::read_dir(dir.join("backups")).unwrap().count();
        assert_eq!(copies, 1, "the replaced database is kept");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
