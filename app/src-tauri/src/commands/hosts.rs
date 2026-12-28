//! Hosts, groups, identities, tags, port forwards and known hosts.

use std::sync::Arc;

use kiitos_core::hosts::{
    Group, GroupDeleteMode, GroupInput, Host, HostInput, Identity, IdentityInput, PortForward,
    PortForwardInput,
};
use kiitos_core::known_hosts::KnownHost;
use tauri::State;

use crate::error::AppResult;
use crate::state::AppState;

type S<'a> = State<'a, Arc<AppState>>;

#[tauri::command]
pub async fn hosts_list(state: S<'_>) -> AppResult<Vec<Host>> {
    state.vault().await?;
    Ok(state.db.list_hosts().await?)
}

#[tauri::command]
pub async fn host_get(state: S<'_>, id: String) -> AppResult<Host> {
    state.vault().await?;
    Ok(state.db.get_host(&id).await?)
}

#[tauri::command]
pub async fn host_save(state: S<'_>, id: Option<String>, input: HostInput) -> AppResult<Host> {
    let v = state.vault().await?;
    let before = match id.as_deref() {
        Some(i) => state.db.resolve_host(i).await.ok(),
        None => None,
    };
    let secret_changed = input.password.is_some() || input.clear_password;
    let host = state.db.save_host(&v, id.as_deref(), input).await?;
    // Only connection settings require a new connection; notes, tags or
    // colors must not interrupt open sessions.
    if let Some(before) = before {
        let after = state.db.resolve_host(&host.id).await?;
        if secret_changed || crate::connect::connection_changed(&before, &after) {
            crate::connect::disconnect(&state, &host.id).await;
        }
    }
    Ok(host)
}

#[tauri::command]
pub async fn host_delete(state: S<'_>, id: String) -> AppResult<()> {
    state.vault().await?;
    crate::connect::disconnect(&state, &id).await;
    Ok(state.db.delete_host(&id).await?)
}

#[tauri::command]
pub async fn host_set_favorite(state: S<'_>, id: String, favorite: bool) -> AppResult<()> {
    state.vault().await?;
    Ok(state.db.set_favorite(&id, favorite).await?)
}

#[tauri::command]
pub async fn hosts_move(state: S<'_>, ids: Vec<String>, group_id: Option<String>) -> AppResult<()> {
    state.vault().await?;
    Ok(state.db.move_hosts(&ids, group_id.as_deref()).await?)
}

#[tauri::command]
pub async fn host_duplicate(state: S<'_>, id: String) -> AppResult<Host> {
    let v = state.vault().await?;
    let h = state.db.get_host(&id).await?;
    let resolved_password = match state.db.host_password_secret(&id).await? {
        Some(sid) => {
            Some(String::from_utf8_lossy(&state.db.get_secret(&v, &sid).await?).into_owned())
        }
        None => None,
    };
    let mut input = kiitos_portable::export::host_to_input(h);
    input.name = kiitos_i18n::t!("hosts.copy", name = input.name);
    input.password = resolved_password;
    Ok(state.db.save_host(&v, None, input).await?)
}

#[tauri::command]
pub async fn groups_list(state: S<'_>) -> AppResult<Vec<Group>> {
    state.vault().await?;
    Ok(state.db.list_groups().await?)
}

#[tauri::command]
pub async fn group_save(state: S<'_>, id: Option<String>, input: GroupInput) -> AppResult<Group> {
    state.vault().await?;
    Ok(match id {
        Some(id) => state.db.update_group(&id, input).await?,
        None => state.db.create_group(input).await?,
    })
}

#[tauri::command]
pub async fn group_delete(state: S<'_>, id: String, mode: GroupDeleteMode) -> AppResult<()> {
    state.vault().await?;
    state.db.delete_group(&id, mode).await?;
    crate::connect::prune_deleted(&state).await;
    Ok(())
}

#[tauri::command]
pub async fn tags_list(state: S<'_>) -> AppResult<Vec<String>> {
    state.vault().await?;
    Ok(state.db.list_tags().await?)
}

#[tauri::command]
pub async fn identities_list(state: S<'_>) -> AppResult<Vec<Identity>> {
    state.vault().await?;
    Ok(state.db.list_identities().await?)
}

#[tauri::command]
pub async fn identity_save(
    state: S<'_>,
    id: Option<String>,
    input: IdentityInput,
) -> AppResult<Identity> {
    let v = state.vault().await?;
    // A new password gets a new secret id, so pooled connections that used
    // the identity notice the change and reconnect.
    Ok(state.db.save_identity(&v, id.as_deref(), input).await?)
}

#[tauri::command]
pub async fn identity_delete(state: S<'_>, id: String) -> AppResult<()> {
    state.vault().await?;
    Ok(state.db.delete_identity(&id).await?)
}

#[tauri::command]
pub async fn forwards_list(state: S<'_>, host_id: Option<String>) -> AppResult<Vec<PortForward>> {
    state.vault().await?;
    Ok(state.db.list_forwards(host_id.as_deref()).await?)
}

#[tauri::command]
pub async fn forward_save(
    state: S<'_>,
    id: Option<String>,
    input: PortForwardInput,
) -> AppResult<PortForward> {
    state.vault().await?;
    let saved = state.db.save_forward(id.as_deref(), input).await?;
    let running = state.forwards.lock().await.contains_key(&saved.id);
    if running {
        crate::commands::tunnels::stop_forward(&state, &saved.id).await;
        crate::commands::tunnels::start(state.inner(), &saved.id).await?;
    }
    Ok(saved)
}

#[tauri::command]
pub async fn forward_delete(state: S<'_>, id: String) -> AppResult<()> {
    state.vault().await?;
    crate::commands::tunnels::stop_forward(&state, &id).await;
    Ok(state.db.delete_forward(&id).await?)
}

#[tauri::command]
pub async fn known_hosts_list(state: S<'_>) -> AppResult<Vec<KnownHost>> {
    state.vault().await?;
    Ok(state.db.list_known_hosts().await?)
}

#[tauri::command]
pub async fn known_host_delete(state: S<'_>, id: String) -> AppResult<()> {
    state.vault().await?;
    Ok(state.db.delete_known_host(&id).await?)
}
