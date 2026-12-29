//! Builds SSH connections for hosts: inheritance, jump chains, credentials,
//! host key prompts, and a per-host connection pool.

use std::sync::Arc;
use std::time::Duration;

use kiitos_core::hosts::{AuthMethod, ResolvedHost};
use kiitos_core::known_hosts::HostKeyStatus;
use kiitos_ssh::{
    AuthCredential, ConnectTarget, HostKeyInfo, HostKeyVerifier, SshConnection, connect_chain,
};
use serde_json::json;
use tokio::sync::Mutex;
use zeroize::Zeroizing;

use crate::error::{AppError, AppResult};
use crate::state::{AppState, HostKeyDecision, PromptAnswer};

const MAX_JUMPS: usize = 8;
const PROMPT_TIMEOUT: Duration = Duration::from_secs(300);

fn verifier(state: Arc<AppState>) -> HostKeyVerifier {
    Arc::new(move |info: HostKeyInfo| {
        let state = state.clone();
        Box::pin(async move {
            let status = match state
                .db
                .check_host_key(
                    &info.host,
                    info.port,
                    &info.key_type,
                    &info.fingerprint_sha256,
                )
                .await
            {
                Ok(s) => s,
                Err(e) => {
                    tracing::error!("host key check failed: {e}");
                    return false;
                }
            };
            if status == HostKeyStatus::Trusted {
                return true;
            }
            let answer = state
                .ask(
                    "ssh://host-key",
                    json!({ "info": info, "status": status }),
                    PROMPT_TIMEOUT,
                )
                .await;
            match answer {
                Some(PromptAnswer::HostKey {
                    decision: HostKeyDecision::Always,
                }) => {
                    let _ = state
                        .db
                        .trust_host_key(
                            &info.host,
                            info.port,
                            &info.key_type,
                            &info.fingerprint_sha256,
                            &info.public_key,
                        )
                        .await;
                    true
                }
                Some(PromptAnswer::HostKey {
                    decision: HostKeyDecision::Once,
                }) => true,
                _ => false,
            }
        })
    })
}

async fn ask_secret(
    state: &AppState,
    r: &ResolvedHost,
    what: &str,
) -> AppResult<Zeroizing<String>> {
    let answer = state
        .ask(
            "ssh://credential",
            json!({ "host_id": r.host_id, "host": r.name, "username": r.username, "what": what }),
            PROMPT_TIMEOUT,
        )
        .await;
    match answer {
        Some(PromptAnswer::Secret {
            value: Some(v),
            remember,
        }) => {
            if remember && what == "password" {
                let vault = state.vault().await?;
                let host = state.db.get_host(&r.host_id).await?;
                let mut input = kiitos_portable::export::host_to_input(host);
                input.password = Some(v.clone());
                if input.auth_method.is_none() || input.auth_method == Some(AuthMethod::Ask) {
                    input.auth_method = Some(AuthMethod::Password);
                }
                state.db.save_host(&vault, Some(&r.host_id), input).await?;
            }
            Ok(Zeroizing::new(v))
        }
        _ => Err(AppError::coded("cancelled", "credential prompt cancelled")),
    }
}

async fn credential(state: &AppState, r: &ResolvedHost) -> AppResult<AuthCredential> {
    let agent_path = state.settings().await.agent_path;
    Ok(match r.auth_method {
        AuthMethod::Password => match &r.password_secret_id {
            Some(sid) => {
                let vault = state.vault().await?;
                let bytes = state.db.get_secret(&vault, sid).await?;
                AuthCredential::Password(Zeroizing::new(
                    String::from_utf8_lossy(&bytes).into_owned(),
                ))
            }
            None => AuthCredential::Password(ask_secret(state, r, "password").await?),
        },
        AuthMethod::Key => {
            let key_id = r
                .key_id
                .as_ref()
                .ok_or_else(|| AppError::coded("no_key", "host has no key"))?;
            let vault = state.vault().await?;
            AuthCredential::Key {
                private_key: state.db.key_private(&vault, key_id).await?,
                passphrase: None,
            }
        }
        AuthMethod::Agent => AuthCredential::Agent { path: agent_path },
        AuthMethod::Ask | AuthMethod::Identity => {
            AuthCredential::Password(ask_secret(state, r, "password").await?)
        }
    })
}

/// Resolves the hop chain: [jump_n, …, jump_1, host].
pub async fn build_chain(state: &AppState, host_id: &str) -> AppResult<Vec<ConnectTarget>> {
    let mut resolved = Vec::new();
    let mut cur = Some(host_id.to_string());
    while let Some(id) = cur {
        if resolved.len() > MAX_JUMPS {
            return Err(AppError::coded("jump_depth", "too many jump hosts"));
        }
        let r = state.db.resolve_host(&id).await?;
        cur = r.jump_host_id.clone();
        resolved.push(r);
    }
    resolved.reverse();
    let agent_path = state.settings().await.agent_path;
    let mut chain = Vec::new();
    for r in resolved {
        let auth = credential(state, &r).await?;
        chain.push(ConnectTarget {
            label: r.name.clone(),
            address: r.address.clone(),
            port: r.port,
            username: r.username.clone(),
            auth,
            keepalive_secs: r.keepalive_secs.or(Some(30)),
            agent_forwarding: r.agent_forwarding,
            agent_path: agent_path.clone(),
            connect_timeout: Duration::from_secs(20),
        });
    }
    Ok(chain)
}

/// Opens a fresh connection to a host.
pub async fn connect_fresh(state: &Arc<AppState>, host_id: &str) -> AppResult<SshConnection> {
    let chain = build_chain(state, host_id).await?;
    for (hop, target) in chain.iter().enumerate() {
        tracing::debug!(
            "ssh {host_id}: hop {} of {}: {}:{}, {}",
            hop + 1,
            chain.len(),
            target.address,
            target.port,
            match &target.auth {
                AuthCredential::Password(_) => "password",
                AuthCredential::Key { .. } => "key",
                AuthCredential::Agent { .. } => "agent",
            }
        );
    }
    let started = std::time::Instant::now();
    let result = connect_chain(chain, verifier(state.clone())).await;
    let ms = started.elapsed().as_millis();
    match &result {
        Ok(_) => tracing::debug!("ssh {host_id}: connected in {ms} ms"),
        Err(e) => tracing::debug!("ssh {host_id}: failed after {ms} ms: {e}"),
    }
    Ok(result?)
}

fn same_destination(a: &[ResolvedHost], b: &[ResolvedHost]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(a, b)| !connection_changed(a, b))
}

/// The connection already open for the host with its current settings, if
/// any. Never connects.
pub async fn open_connection(
    state: &AppState,
    host_id: &str,
) -> AppResult<Option<Arc<SshConnection>>> {
    let current = resolve_chain(state, host_id).await?;
    let pooled = state.connections.lock().await.get(host_id).cloned();
    Ok(pooled
        .filter(|(c, snapshot)| !c.is_closed() && same_destination(snapshot, &current))
        .map(|(c, _)| c))
}

/// Returns a pooled connection for the host, opening it if needed.
pub async fn connection(state: &Arc<AppState>, host_id: &str) -> AppResult<Arc<SshConnection>> {
    let lock = {
        let mut locks = state.connect_locks.lock().await;
        locks
            .entry(host_id.to_string())
            .or_insert_with(|| Arc::new(Mutex::new(())))
            .clone()
    };
    let _guard = lock.lock().await;
    // Settings may have changed through a group, identity or jump host:
    // reuse the pooled connection only if the resolved settings still match.
    let current = resolve_chain(state, host_id).await?;
    let pooled = state.connections.lock().await.get(host_id).cloned();
    if let Some((c, snapshot)) = pooled {
        if !c.is_closed() && same_destination(&snapshot, &current) {
            return Ok(c);
        }
        disconnect(state, host_id).await;
    }
    let conn = Arc::new(connect_fresh(state, host_id).await?);
    // Connecting may store a password the user chose to remember. Keep the
    // new snapshot only if nothing else changed meanwhile; otherwise keep
    // the old one so the next lookup reconnects with the new settings.
    let after = resolve_chain(state, host_id)
        .await
        .unwrap_or_else(|_| current.clone());
    let only_secret_changed = after.len() == current.len()
        && after.iter().zip(&current).all(|(a, b)| {
            let mut a = a.clone();
            a.password_secret_id = b.password_secret_id.clone();
            a.auth_method = if a.auth_method == kiitos_core::hosts::AuthMethod::Password
                && b.auth_method == kiitos_core::hosts::AuthMethod::Ask
            {
                b.auth_method
            } else {
                a.auth_method
            };
            !connection_changed(&a, b)
        });
    let current = if only_secret_changed { after } else { current };
    state
        .connections
        .lock()
        .await
        .insert(host_id.to_string(), (conn.clone(), current));
    Ok(conn)
}

/// Resolved settings of the host and each jump host it goes through.
pub async fn resolve_chain(state: &AppState, host_id: &str) -> AppResult<Vec<ResolvedHost>> {
    let mut out = Vec::new();
    let mut cur = Some(host_id.to_string());
    while let Some(id) = cur {
        if out.len() > MAX_JUMPS {
            return Err(AppError::coded("jump_depth", "too many jump hosts"));
        }
        let r = state.db.resolve_host(&id).await?;
        cur = r.jump_host_id.clone();
        out.push(r);
    }
    Ok(out)
}

/// Disconnects pooled hosts and tunnels whose host no longer exists.
pub async fn prune_deleted(state: &AppState) {
    let existing: std::collections::HashSet<String> = state
        .db
        .list_hosts()
        .await
        .unwrap_or_default()
        .into_iter()
        .map(|h| h.id)
        .collect();
    let mut ids: Vec<String> = state.connections.lock().await.keys().cloned().collect();
    ids.extend(
        state
            .forwards
            .lock()
            .await
            .values()
            .map(|f| f.host_id.clone()),
    );
    for id in ids.into_iter().filter(|id| !existing.contains(id)) {
        disconnect(state, &id).await;
    }
}

/// True when a change requires reconnecting.
pub fn connection_changed(a: &ResolvedHost, b: &ResolvedHost) -> bool {
    a.address != b.address
        || a.port != b.port
        || a.username != b.username
        || a.auth_method != b.auth_method
        || a.key_id != b.key_id
        || a.password_secret_id != b.password_secret_id
        || a.jump_host_id != b.jump_host_id
        || a.agent_forwarding != b.agent_forwarding
        || a.keepalive_secs != b.keepalive_secs
}

/// Drops the pooled connection of a host, with its SFTP session and tunnels.
pub async fn disconnect(state: &AppState, host_id: &str) {
    // Another server or user may answer next time: learn sudo again.
    state.sudo_modes.lock().await.remove(host_id);
    state.stats_samples.lock().await.remove(host_id);
    let stale: Vec<String> = state
        .forwards
        .lock()
        .await
        .values()
        .filter(|f| f.host_id == host_id)
        .map(|f| f.forward_id.clone())
        .collect();
    for id in stale {
        crate::commands::tunnels::stop_forward(state, &id).await;
    }
    state.sftp_sessions.lock().await.remove(host_id);
    if let Some((c, _)) = state.connections.lock().await.remove(host_id) {
        c.disconnect().await;
    }
}
