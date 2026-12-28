//! Vault, settings and prompt commands.

use std::sync::Arc;

use kiitos_vault::KdfParams;
use serde::Serialize;
use tauri::State;
use ts_rs::TS;

use crate::error::{AppError, AppResult};
use crate::settings::{self, AppSettings};
use crate::state::{AppState, PromptAnswer, VaultStatus};

type S<'a> = State<'a, Arc<AppState>>;

const MIN_PASSWORD: usize = 8;

#[tauri::command]
pub async fn vault_status(state: S<'_>) -> AppResult<VaultStatus> {
    state.status().await
}

#[tauri::command]
pub async fn vault_create(
    state: S<'_>,
    password: String,
    remember: bool,
) -> AppResult<VaultStatus> {
    let password = zeroize::Zeroizing::new(password);
    if password.chars().count() < MIN_PASSWORD {
        return Err(AppError::coded(
            "weak_password",
            "master password too short",
        ));
    }
    let v = state
        .db
        .create_vault(password.as_bytes(), KdfParams::default())
        .await?;
    // The vault exists now: a keyring failure must not hide it from the user.
    if let Err(e) = apply_remember(&state, &v, remember).await {
        tracing::warn!("could not remember the vault key: {e}");
        let _ = apply_remember(&state, &v, false).await;
    }
    state.set_vault(v).await;
    state.status().await
}

#[tauri::command]
pub async fn vault_unlock(
    state: S<'_>,
    password: String,
    remember: bool,
) -> AppResult<VaultStatus> {
    let password = zeroize::Zeroizing::new(password);
    let v = state.db.unlock_vault(password.as_bytes()).await?;
    if let Err(e) = apply_remember(&state, &v, remember).await {
        tracing::warn!("could not remember the vault key: {e}");
        let _ = apply_remember(&state, &v, false).await;
    }
    state.set_vault(v).await;
    state.status().await
}

async fn apply_remember(
    state: &AppState,
    v: &kiitos_vault::UnlockedVault,
    remember: bool,
) -> AppResult<()> {
    let mut s = state.settings.write().await;
    if remember {
        state.remember_dek(v).await?;
    } else {
        state.forget_dek().await;
    }
    if s.remember_on_device != remember {
        s.remember_on_device = remember;
        state.db.set_setting(settings::KEY, &*s).await?;
    }
    Ok(())
}

#[tauri::command]
pub async fn vault_lock(state: S<'_>) -> AppResult<()> {
    state.lock().await;
    Ok(())
}

#[tauri::command]
pub async fn vault_change_password(state: S<'_>, current: String, new: String) -> AppResult<()> {
    let (current, new) = (
        zeroize::Zeroizing::new(current),
        zeroize::Zeroizing::new(new),
    );
    if new.chars().count() < MIN_PASSWORD {
        return Err(AppError::coded(
            "weak_password",
            "master password too short",
        ));
    }
    let v = state.vault().await?;
    let remember = state.settings().await.remember_on_device;
    // The keyring account follows the vault salt, which changes with the
    // password: drop the old entry and store the key under the new one.
    if remember {
        state.forget_dek().await;
    }
    state
        .db
        .change_master_password(&v, current.as_bytes(), new.as_bytes())
        .await?;
    if remember && let Err(e) = state.remember_dek(&v).await {
        tracing::warn!("could not remember the vault key after a password change: {e}");
    }
    Ok(())
}

/// Reports user activity (throttled by the interface) for auto-lock.
#[tauri::command]
pub fn vault_touch(state: S<'_>) {
    state.touch();
}

#[tauri::command]
pub async fn prompt_answer(
    state: S<'_>,
    request_id: String,
    answer: PromptAnswer,
) -> AppResult<()> {
    if let Some(tx) = state.prompts.lock().await.remove(&request_id) {
        let _ = tx.send(answer);
    }
    Ok(())
}

/// For the interface to resolve the `system` language like Rust does.
#[tauri::command]
pub fn system_locale() -> Option<String> {
    settings::system_locale()
}

#[tauri::command]
pub async fn settings_get(state: S<'_>) -> AppResult<AppSettings> {
    Ok(state.settings().await)
}

#[tauri::command]
pub async fn settings_save(
    state: S<'_>,
    app: tauri::AppHandle,
    mut value: AppSettings,
) -> AppResult<AppSettings> {
    value.normalize_modules();
    value.stats_interval_secs = value.stats_interval_secs.clamp(2, 60);
    // Held until saved: runs are admitted under the read lock, so none can
    // start between this check and the module being off.
    let mut current = state.settings.write().await;
    let previous = current.clone();
    if previous.module_enabled(settings::AUTOMATIONS)
        && !value.module_enabled(settings::AUTOMATIONS)
        && !state.runs.cancel.lock().await.is_empty()
    {
        return Err(AppError::coded(
            "automation_busy",
            "an automation is running",
        ));
    }
    if previous.remember_on_device && !value.remember_on_device {
        state.forget_dek().await;
    }
    if !previous.remember_on_device && value.remember_on_device {
        let v = state.vault().await?;
        state.remember_dek(&v).await?;
    }
    if previous.start_with_system != value.start_with_system {
        use tauri_plugin_autostart::ManagerExt;
        let m = app.autolaunch();
        let _ = if value.start_with_system {
            m.enable()
        } else {
            m.disable()
        };
    }
    if !previous.module_enabled(settings::AUTOMATIONS)
        && value.module_enabled(settings::AUTOMATIONS)
    {
        // Schedules resume from now: what fell in the time the module was
        // turned off is neither run late nor recorded as missed.
        super::automations::skip_until_now(&state).await?;
    }
    state.db.set_setting(settings::KEY, &value).await?;
    *current = value.clone();
    if previous.language != value.language {
        settings::apply_language(&value.language);
        if let Err(e) = crate::tray::translate(&app) {
            tracing::warn!("could not translate the menus: {e}");
        }
    }
    Ok(value)
}

#[derive(Serialize, TS)]
#[ts(export)]
pub struct AppInfo {
    pub version: String,
    pub semver: String,
    pub os: String,
    pub arch: String,
    pub data_dir: String,
    pub log_dir: String,
}

/// The interface reports whether unsaved editor text is open.
#[tauri::command]
pub fn app_set_unsaved(state: S<'_>, value: bool) {
    state
        .unsaved
        .store(value, std::sync::atomic::Ordering::SeqCst);
}

/// Quits after the user confirmed discarding unsaved text.
#[tauri::command]
pub fn app_quit(app: tauri::AppHandle) {
    app.exit(0);
}

#[tauri::command]
pub async fn app_info(state: S<'_>) -> AppResult<AppInfo> {
    let dirs = crate::paths::dirs();
    Ok(AppInfo {
        version: state.app_version.clone(),
        semver: env!("CARGO_PKG_VERSION").to_string(),
        os: std::env::consts::OS.to_string(),
        arch: std::env::consts::ARCH.to_string(),
        data_dir: dirs.data.display().to_string(),
        log_dir: dirs.logs.display().to_string(),
    })
}

/// Recent log lines for "Copiar diagnóstico" (secrets are never logged).
#[tauri::command]
pub async fn app_diagnostics(state: S<'_>) -> AppResult<String> {
    let dirs = crate::paths::dirs();
    let mut files: Vec<_> = std::fs::read_dir(&dirs.logs)
        .map(|r| r.filter_map(Result::ok).map(|e| e.path()).collect())
        .unwrap_or_default();
    files.sort();
    let mut log = String::new();
    if let Some(last) = files.last() {
        let text = std::fs::read_to_string(last).unwrap_or_default();
        let lines: Vec<&str> = text.lines().collect();
        log = lines[lines.len().saturating_sub(200)..].join("\n");
    }
    Ok(format!(
        "Kiitos {}\nOS: {} {}\n\n--- log ---\n{}",
        state.app_version,
        std::env::consts::OS,
        std::env::consts::ARCH,
        log
    ))
}
