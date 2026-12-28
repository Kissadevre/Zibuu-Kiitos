//! Open tabs of the last session and named sets of tabs.

use std::sync::Arc;

use kiitos_core::workspaces::{SavedWorkspace, WorkspaceLayout};
use tauri::State;

use crate::error::AppResult;
use crate::state::AppState;

type S<'a> = State<'a, Arc<AppState>>;

#[tauri::command]
pub async fn session_last(state: S<'_>) -> AppResult<Option<WorkspaceLayout>> {
    state.vault().await?;
    Ok(state.db.last_session().await?)
}

#[tauri::command]
pub async fn session_save(state: S<'_>, layout: WorkspaceLayout) -> AppResult<()> {
    state.vault().await?;
    Ok(state.db.save_last_session(&layout).await?)
}

#[tauri::command]
pub async fn workspace_list(state: S<'_>) -> AppResult<Vec<SavedWorkspace>> {
    state.vault().await?;
    Ok(state.db.saved_workspaces().await?)
}

#[tauri::command]
pub async fn workspace_save(
    state: S<'_>,
    id: Option<String>,
    name: String,
    layout: WorkspaceLayout,
) -> AppResult<()> {
    state.vault().await?;
    Ok(state
        .db
        .save_workspace(id.as_deref(), &name, &layout)
        .await?)
}

#[tauri::command]
pub async fn workspace_delete(state: S<'_>, id: String) -> AppResult<()> {
    state.vault().await?;
    Ok(state.db.delete_workspace(&id).await?)
}
