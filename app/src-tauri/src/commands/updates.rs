//! Updates with beta and stable channels (docs/RELEASES.md).

use std::sync::Arc;

use serde::Serialize;
use tauri::State;
use tauri_plugin_updater::UpdaterExt;
use ts_rs::TS;

use crate::error::{AppError, AppResult};
use crate::state::AppState;

type S<'a> = State<'a, Arc<AppState>>;

const BASE: &str = "https://github.com/Kissadevre/Zibuu-Kiitos/releases/download/updater";

#[derive(Serialize, TS)]
#[ts(export)]
pub struct UpdateInfo {
    pub version: String,
    pub current_version: String,
    pub notes: Option<String>,
    pub date: Option<String>,
}

fn upd_err(e: tauri_plugin_updater::Error) -> AppError {
    AppError::coded("update", e.to_string())
}

#[tauri::command]
pub async fn update_check(state: S<'_>, app: tauri::AppHandle) -> AppResult<Option<UpdateInfo>> {
    let channel = state.settings().await.update_channel;
    let file = if channel == "beta" {
        "beta.json"
    } else {
        "stable.json"
    };
    let url = format!("{BASE}/{file}")
        .parse()
        .map_err(|e: url::ParseError| AppError::coded("update", e.to_string()))?;
    let updater = app
        .updater_builder()
        .endpoints(vec![url])
        .map_err(upd_err)?
        .build()
        .map_err(upd_err)?;
    let update = updater.check().await.map_err(upd_err)?;
    let info = update.as_ref().map(|u| UpdateInfo {
        version: u.version.clone(),
        current_version: u.current_version.clone(),
        notes: u.body.clone(),
        date: u.date.map(|d| d.to_string()),
    });
    *state.pending_update.lock().await = update;
    Ok(info)
}

/// Downloads and installs the update found by `update_check`, then restarts.
#[tauri::command]
pub async fn update_install(state: S<'_>, app: tauri::AppHandle) -> AppResult<()> {
    // Installing restarts the app: unsaved editor text would be lost.
    if state.unsaved.load(std::sync::atomic::Ordering::SeqCst) {
        return Err(AppError::coded(
            "unsaved_changes",
            "save or discard the open changes first",
        ));
    }
    let update = state
        .pending_update
        .lock()
        .await
        .take()
        .ok_or_else(|| AppError::coded("update", "no update pending"))?;
    let bytes = update.download(|_, _| {}, || {}).await.map_err(upd_err)?;
    // Unsaved text may have appeared during the download. On Windows the
    // installer ends the process itself, so the check comes before it.
    if state.unsaved.load(std::sync::atomic::Ordering::SeqCst) {
        *state.pending_update.lock().await = Some(update);
        return Err(AppError::coded(
            "unsaved_changes",
            "save or discard the open changes first",
        ));
    }
    update.install(bytes).map_err(upd_err)?;
    app.restart();
}
