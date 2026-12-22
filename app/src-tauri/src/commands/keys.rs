//! SSH key vault and system agent.

use std::sync::Arc;

use kiitos_core::keys::{NewKey, SshKey};
use kiitos_ssh::keys::{self, KeyAlgorithm, KeyInfo};
use serde::Serialize;
use tauri::State;
use ts_rs::TS;

use crate::error::{AppError, AppResult};
use crate::state::AppState;

type S<'a> = State<'a, Arc<AppState>>;

async fn store(
    state: &AppState,
    name: &str,
    parsed: &keys::ParsedKey,
    passphrase: Option<&str>,
) -> AppResult<SshKey> {
    let v = state.vault().await?;
    Ok(state
        .db
        .add_key(
            &v,
            NewKey {
                name,
                algorithm: &parsed.info.algorithm,
                bits: parsed.info.bits,
                comment: &parsed.info.comment,
                fingerprint_sha256: &parsed.info.fingerprint_sha256,
                public_key: &parsed.info.public_key,
                private_openssh: &parsed.openssh_private,
                passphrase,
            },
        )
        .await?)
}

#[tauri::command]
pub async fn keys_list(state: S<'_>) -> AppResult<Vec<SshKey>> {
    state.vault().await?;
    Ok(state.db.list_keys().await?)
}

#[tauri::command]
pub async fn key_generate(
    state: S<'_>,
    name: String,
    algorithm: KeyAlgorithm,
    comment: String,
) -> AppResult<SshKey> {
    state.vault().await?;
    let parsed = tokio::task::spawn_blocking(move || keys::generate(algorithm, &comment))
        .await
        .map_err(|e| AppError::coded("key", e.to_string()))??;
    store(&state, &name, &parsed, None).await
}

#[derive(Serialize, TS)]
#[ts(export)]
pub struct KeyInspect {
    pub needs_passphrase: bool,
    pub info: Option<KeyInfo>,
}

/// Checks pasted text before import (never stores anything).
#[tauri::command]
pub async fn key_inspect(
    state: S<'_>,
    text: String,
    passphrase: Option<String>,
    file_token: Option<String>,
) -> AppResult<KeyInspect> {
    state.vault().await?;
    let text = key_text(&state, text, file_token.as_deref()).await?;
    let passphrase = passphrase.map(zeroize::Zeroizing::new);
    let needs = keys::needs_passphrase(&text);
    if needs && passphrase.is_none() {
        return Ok(KeyInspect {
            needs_passphrase: true,
            info: None,
        });
    }
    let parsed = keys::parse_private(&text, passphrase.as_ref().map(|p| p.as_str()))?;
    // Parsed successfully: nothing else is needed to import it.
    Ok(KeyInspect {
        needs_passphrase: false,
        info: Some(parsed.info),
    })
}

#[tauri::command]
pub async fn key_import(
    state: S<'_>,
    name: String,
    text: String,
    passphrase: Option<String>,
    keep_passphrase: bool,
    file_token: Option<String>,
) -> AppResult<SshKey> {
    let text = key_text(&state, text, file_token.as_deref()).await?;
    let passphrase = passphrase.map(zeroize::Zeroizing::new);
    let parsed = keys::parse_private(&text, passphrase.as_ref().map(|p| p.as_str()))?;
    let keep = if keep_passphrase {
        passphrase.as_ref().map(|p| p.as_str())
    } else {
        None
    };
    let key = store(&state, &name, &parsed, keep).await?;
    if let Some(t) = file_token {
        state.picked_keys.lock().await.remove(&t);
    }
    Ok(key)
}

/// A key file chosen by the user. Its contents stay in Rust; the interface
/// only gets a token to pass to `key_inspect` / `key_import`.
#[derive(Serialize, TS)]
#[ts(export)]
pub struct PickedKeyFile {
    pub token: String,
    pub name: String,
}

#[tauri::command]
pub async fn key_pick_file(
    state: S<'_>,
    app: tauri::AppHandle,
) -> AppResult<Option<PickedKeyFile>> {
    state.vault().await?;
    let Some(path) = crate::commands::portable::pick_open(&app, "", &[]).await else {
        return Ok(None);
    };
    let text = zeroize::Zeroizing::new(crate::commands::portable::read_limited(&path).await?);
    let token = kiitos_core::new_id();
    let mut files = state.picked_keys.lock().await;
    files.clear(); // only the latest pick is kept
    files.insert(token.clone(), text);
    Ok(Some(PickedKeyFile {
        token,
        name: path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default(),
    }))
}

/// Forgets a picked key file (import cancelled).
#[tauri::command]
pub async fn key_forget_file(state: S<'_>, token: String) -> AppResult<()> {
    state.picked_keys.lock().await.remove(&token);
    Ok(())
}

/// Key text from a picked file token or from pasted text.
async fn key_text(
    state: &AppState,
    text: String,
    file_token: Option<&str>,
) -> AppResult<zeroize::Zeroizing<String>> {
    match file_token {
        Some(t) => state
            .picked_keys
            .lock()
            .await
            .get(t)
            .cloned()
            .ok_or_else(|| AppError::coded("not_found", "picked file expired")),
        None => Ok(zeroize::Zeroizing::new(text)),
    }
}

#[tauri::command]
pub async fn key_rename(state: S<'_>, id: String, name: String) -> AppResult<SshKey> {
    state.vault().await?;
    Ok(state.db.rename_key(&id, &name).await?)
}

#[tauri::command]
pub async fn key_delete(state: S<'_>, id: String) -> AppResult<()> {
    state.vault().await?;
    Ok(state.db.delete_key(&id).await?)
}

/// Exports the private key to a file after re-checking the master password.
#[tauri::command]
pub async fn key_export_private(
    state: S<'_>,
    app: tauri::AppHandle,
    id: String,
    master_password: String,
    passphrase: Option<String>,
) -> AppResult<Option<String>> {
    let v = state.vault().await?;
    let master = zeroize::Zeroizing::new(master_password);
    let meta = state
        .db
        .vault_meta()
        .await?
        .ok_or(AppError::Core(kiitos_core::CoreError::VaultMissing))?;
    let ok = tokio::task::spawn_blocking(move || {
        kiitos_vault::UnlockedVault::verify_password(&meta, master.as_bytes())
    })
    .await
    .unwrap_or(false);
    if !ok {
        return Err(AppError::coded("wrong_password", "wrong master password"));
    }
    let key = state.db.get_key(&id).await?;
    let private = state.db.key_private(&v, &id).await?;
    let out = keys::export_private(&private, passphrase.as_deref())?;
    let file = key.name.replace(['/', '\\', ' '], "_");
    let Some(path) = crate::commands::portable::pick_save(&app, &file, "OpenSSH", &[]).await else {
        return Ok(None);
    };
    write_private(&path, out.as_bytes())?;
    Ok(Some(path.display().to_string()))
}

/// Writes a private key readable only by the user (0600 from creation on Unix).
fn write_private(path: &std::path::Path, data: &[u8]) -> AppResult<()> {
    use std::io::Write;
    let mut opts = std::fs::OpenOptions::new();
    opts.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
        opts.mode(0o600);
        // An existing file keeps its mode: restrict it before writing.
        if path.exists() {
            std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600))?;
        }
    }
    let mut f = opts.open(path)?;
    f.write_all(data)?;
    f.sync_all()?;
    Ok(())
}

/// Saves the public key to a `.pub` file.
#[tauri::command]
pub async fn key_export_public(
    state: S<'_>,
    app: tauri::AppHandle,
    id: String,
) -> AppResult<Option<String>> {
    state.vault().await?;
    let key = state.db.get_key(&id).await?;
    let file = format!("{}.pub", key.name.replace(['/', '\\', ' '], "_"));
    let Some(path) = crate::commands::portable::pick_save(&app, &file, "OpenSSH", &["pub"]).await
    else {
        return Ok(None);
    };
    tokio::fs::write(&path, format!("{}\n", key.public_key)).await?;
    Ok(Some(path.display().to_string()))
}

/// Appends a key to `~/.ssh/authorized_keys` on a host (like `ssh-copy-id`).
#[tauri::command]
pub async fn key_deploy(state: S<'_>, key_id: String, host_id: String) -> AppResult<()> {
    state.vault().await?;
    let st = state.inner().clone();
    let key = st.db.get_key(&key_id).await?;
    let conn = crate::connect::connection(&st, &host_id).await?;
    let out = conn
        .exec(&keys::deploy_command(&key.public_key), 64 * 1024)
        .await?;
    if out.stdout.contains("KIITOS_DEPLOYED") {
        Ok(())
    } else {
        Err(AppError::coded(
            "deploy_failed",
            format!("{} {}", out.stdout, out.stderr).trim().to_string(),
        ))
    }
}

#[tauri::command]
pub async fn agent_keys(state: S<'_>) -> AppResult<Vec<kiitos_ssh::AgentKey>> {
    state.vault().await?;
    let path = state.settings().await.agent_path;
    Ok(kiitos_ssh::list_agent_keys(path.as_deref()).await?)
}

#[cfg(all(test, unix))]
mod tests {
    use std::os::unix::fs::PermissionsExt;

    #[test]
    fn private_exports_are_owner_only() {
        let p = std::env::temp_dir().join(format!("kiitos-key-{}", std::process::id()));
        std::fs::write(&p, b"old").unwrap();
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o644)).unwrap();
        super::write_private(&p, b"secret").unwrap();
        let mode = std::fs::metadata(&p).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600);
        assert_eq!(std::fs::read(&p).unwrap(), b"secret");
        std::fs::remove_file(&p).unwrap();
    }
}
