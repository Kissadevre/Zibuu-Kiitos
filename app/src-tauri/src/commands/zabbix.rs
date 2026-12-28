//! Zabbix servers, problems, metrics and links; background problem poller.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::Duration;

use kiitos_core::zabbix::{ZabbixLink, ZabbixServer, ZabbixServerInput};
use kiitos_zabbix::{Client, ZHost, ZItem, ZPoint, ZProblem, ZProblemUpdate, ZUpdateResult};
use serde::Serialize;
use tauri::{Emitter, State};
use tokio::sync::Mutex;
use ts_rs::TS;

use crate::error::{AppError, AppResult};
use crate::state::AppState;

type S<'a> = State<'a, Arc<AppState>>;

fn zerr(e: kiitos_zabbix::ZabbixError) -> AppError {
    AppError::coded(e.code(), e.to_string())
}

/// Poller state: known problem ids per server and cached tokens.
#[derive(Default)]
pub struct ZabbixState {
    pub known: Mutex<HashMap<String, HashSet<String>>>,
    pub tokens: Mutex<HashMap<String, String>>,
    pub last_poll: Mutex<HashMap<String, i64>>,
    pub summary: Mutex<HashMap<String, ServerProblems>>,
}

#[derive(Debug, Clone, Serialize, TS)]
#[ts(export)]
pub struct ServerProblems {
    pub server_id: String,
    pub server_name: String,
    pub ok: bool,
    pub error: Option<String>,
    pub problems: Vec<ZProblem>,
    pub fetched_at: i64,
}

async fn client(state: &AppState, server: &ZabbixServer) -> AppResult<Client> {
    let token = {
        let cached = state.zabbix.tokens.lock().await.get(&server.id).cloned();
        match cached {
            Some(t) => t,
            None => {
                let vault = state
                    .vault_if_unlocked()
                    .await
                    .ok_or(AppError::Core(kiitos_core::CoreError::Locked))?;
                let t = state
                    .db
                    .zabbix_token(&vault, &server.id)
                    .await?
                    .ok_or_else(|| AppError::coded("zabbix_token", "missing token"))?;
                state
                    .zabbix
                    .tokens
                    .lock()
                    .await
                    .insert(server.id.clone(), t.clone());
                t
            }
        }
    };
    Client::new(
        &server.url,
        &token,
        server.verify_tls,
        Duration::from_secs(20),
    )
    .map_err(zerr)
}

async fn server(state: &AppState, id: &str) -> AppResult<ZabbixServer> {
    Ok(state.db.get_zabbix_server(id).await?)
}

#[tauri::command]
pub async fn zabbix_servers_list(state: S<'_>) -> AppResult<Vec<ZabbixServer>> {
    state.vault().await?;
    Ok(state.db.list_zabbix_servers().await?)
}

/// Validates URL, version (7.0+) and token before saving.
#[tauri::command]
pub async fn zabbix_server_save(
    state: S<'_>,
    id: Option<String>,
    input: ZabbixServerInput,
) -> AppResult<ZabbixServer> {
    let v = state.vault().await?;
    let token = match (&input.token, &id) {
        (Some(t), _) if !t.trim().is_empty() => t.trim().to_string(),
        (_, Some(existing)) => state
            .db
            .zabbix_token(&v, existing)
            .await?
            .ok_or_else(|| AppError::coded("zabbix_token", "missing token"))?,
        _ => return Err(AppError::coded("zabbix_token", "missing token")),
    };
    let c = Client::new(
        &input.url,
        &token,
        input.verify_tls,
        Duration::from_secs(20),
    )
    .map_err(zerr)?;
    let version = c.version().await.map_err(zerr)?;
    c.check_auth().await.map_err(zerr)?;
    let saved = state
        .db
        .save_zabbix_server(&v, id.as_deref(), input, Some(&version))
        .await?;
    state.zabbix.tokens.lock().await.remove(&saved.id);
    state.zabbix.last_poll.lock().await.remove(&saved.id);
    Ok(saved)
}

#[tauri::command]
pub async fn zabbix_server_delete(state: S<'_>, id: String) -> AppResult<()> {
    state.vault().await?;
    state.zabbix.tokens.lock().await.remove(&id);
    state.zabbix.summary.lock().await.remove(&id);
    state.zabbix.known.lock().await.remove(&id);
    Ok(state.db.delete_zabbix_server(&id).await?)
}

async fn fetch_problems(state: &AppState, s: &ZabbixServer, hostids: &[String]) -> ServerProblems {
    let now = kiitos_core::now_ms();
    let res = async {
        let c = client(state, s).await?;
        c.problems(hostids, 0).await.map_err(zerr)
    }
    .await;
    match res {
        Ok(problems) => ServerProblems {
            server_id: s.id.clone(),
            server_name: s.name.clone(),
            ok: true,
            error: None,
            problems,
            fetched_at: now,
        },
        Err(e) => ServerProblems {
            server_id: s.id.clone(),
            server_name: s.name.clone(),
            ok: false,
            error: Some(e.to_string()),
            problems: Vec::new(),
            fetched_at: now,
        },
    }
}

/// Problems of every server (a failing server does not block the others).
#[tauri::command]
pub async fn zabbix_problems(state: S<'_>, refresh: bool) -> AppResult<Vec<ServerProblems>> {
    state.vault().await?;
    let servers = state.db.list_zabbix_servers().await?;
    let mut out = Vec::new();
    for s in servers {
        let cached = state.zabbix.summary.lock().await.get(&s.id).cloned();
        let p = match cached {
            Some(c) if !refresh => c,
            _ => {
                let p = fetch_problems(&state, &s, &[]).await;
                state
                    .zabbix
                    .summary
                    .lock()
                    .await
                    .insert(s.id.clone(), p.clone());
                p
            }
        };
        out.push(p);
    }
    Ok(out)
}

/// Problems of the Zabbix hosts linked to a Kiitos host.
#[tauri::command]
pub async fn zabbix_host_problems(state: S<'_>, host_id: String) -> AppResult<Vec<ServerProblems>> {
    state.vault().await?;
    let links = state.db.list_zabbix_links().await?;
    let mut out = Vec::new();
    for l in links.into_iter().filter(|l| l.host_id == host_id) {
        let s = server(&state, &l.zabbix_server_id).await?;
        out.push(fetch_problems(&state, &s, &[l.zabbix_hostid]).await);
    }
    Ok(out)
}

/// Closes and/or acknowledges problems of one server.
#[tauri::command]
pub async fn zabbix_update_problems(
    state: S<'_>,
    server_id: String,
    eventids: Vec<String>,
    update: ZProblemUpdate,
) -> AppResult<ZUpdateResult> {
    state.vault().await?;
    let s = server(&state, &server_id).await?;
    let result = client(&state, &s)
        .await?
        .update_problems(&eventids, &update)
        .await
        .map_err(zerr)?;
    state.zabbix.last_poll.lock().await.remove(&server_id);
    Ok(result)
}

#[tauri::command]
pub async fn zabbix_hosts(state: S<'_>, server_id: String) -> AppResult<Vec<ZHost>> {
    state.vault().await?;
    let s = server(&state, &server_id).await?;
    client(&state, &s).await?.hosts().await.map_err(zerr)
}

#[tauri::command]
pub async fn zabbix_items(
    state: S<'_>,
    server_id: String,
    hostid: String,
    search: Option<String>,
) -> AppResult<Vec<ZItem>> {
    state.vault().await?;
    let s = server(&state, &server_id).await?;
    client(&state, &s)
        .await?
        .items(&hostid, search.as_deref())
        .await
        .map_err(zerr)
}

/// Series for an item between `from` and `to` (Unix seconds).
#[tauri::command]
pub async fn zabbix_series(
    state: S<'_>,
    server_id: String,
    item: ZItemArg,
    from: i64,
    to: i64,
) -> AppResult<Vec<ZPoint>> {
    state.vault().await?;
    let s = server(&state, &server_id).await?;
    let z = ZItem {
        itemid: item.itemid,
        hostid: String::new(),
        name: String::new(),
        key: String::new(),
        lastvalue: String::new(),
        lastclock: 0,
        units: String::new(),
        value_type: item.value_type,
    };
    client(&state, &s)
        .await?
        .series(&z, from, to)
        .await
        .map_err(zerr)
}

#[derive(serde::Deserialize, TS)]
#[ts(export)]
pub struct ZItemArg {
    pub itemid: String,
    pub value_type: i64,
}

#[tauri::command]
pub async fn zabbix_links_list(state: S<'_>) -> AppResult<Vec<ZabbixLink>> {
    state.vault().await?;
    Ok(state.db.list_zabbix_links().await?)
}

#[tauri::command]
pub async fn zabbix_link_set(
    state: S<'_>,
    host_id: String,
    server_id: String,
    zabbix_hostid: Option<String>,
) -> AppResult<()> {
    state.vault().await?;
    Ok(state
        .db
        .set_zabbix_link(&host_id, &server_id, zabbix_hostid.as_deref(), "manual")
        .await?)
}

/// Links unlinked Kiitos hosts by address or name; returns how many matched.
#[tauri::command]
pub async fn zabbix_auto_link(state: S<'_>, server_id: String) -> AppResult<u32> {
    state.vault().await?;
    let s = server(&state, &server_id).await?;
    let zhosts = client(&state, &s).await?.hosts().await.map_err(zerr)?;
    let links = state.db.list_zabbix_links().await?;
    let mut n = 0;
    for h in state.db.list_hosts().await? {
        if links
            .iter()
            .any(|l| l.host_id == h.id && l.zabbix_server_id == server_id)
        {
            continue;
        }
        if let Some(z) = kiitos_zabbix::auto_match(&zhosts, &h.name, &h.address) {
            state
                .db
                .set_zabbix_link(&h.id, &server_id, Some(&z.hostid), "auto")
                .await?;
            n += 1;
        }
    }
    Ok(n)
}

/// Background poller: refreshes problems and notifies new ones.
pub fn spawn_poller(state: Arc<AppState>) {
    tauri::async_runtime::spawn(async move {
        loop {
            tokio::time::sleep(Duration::from_secs(5)).await;
            if !state.module_enabled(crate::settings::ZABBIX).await {
                // Turned off: keep no token nor problems in memory. Without
                // `known`, turning it on again does not notify old problems.
                state.zabbix.tokens.lock().await.clear();
                state.zabbix.known.lock().await.clear();
                state.zabbix.last_poll.lock().await.clear();
                state.zabbix.summary.lock().await.clear();
                continue;
            }
            if state.vault_if_unlocked().await.is_none()
                && state.zabbix.tokens.lock().await.is_empty()
            {
                continue;
            }
            let Ok(servers) = state.db.list_zabbix_servers().await else {
                continue;
            };
            let now = kiitos_core::now_ms();
            for s in servers {
                let due = {
                    let last = state
                        .zabbix
                        .last_poll
                        .lock()
                        .await
                        .get(&s.id)
                        .copied()
                        .unwrap_or(0);
                    now - last >= s.poll_interval_secs * 1000
                };
                if !due {
                    continue;
                }
                state
                    .zabbix
                    .last_poll
                    .lock()
                    .await
                    .insert(s.id.clone(), now);
                let p = fetch_problems(&state, &s, &[]).await;
                if !state.module_enabled(crate::settings::ZABBIX).await {
                    break; // Turned off during the request.
                }
                if p.ok {
                    let ids: HashSet<String> =
                        p.problems.iter().map(|x| x.eventid.clone()).collect();
                    let mut known = state.zabbix.known.lock().await;
                    if let Some(prev) = known.get(&s.id) {
                        for pr in p.problems.iter().filter(|x| !prev.contains(&x.eventid)) {
                            if pr.severity >= s.min_severity_notify && !pr.suppressed {
                                let host =
                                    pr.hosts.first().map(|h| h.name.clone()).unwrap_or_default();
                                crate::monitoring::native(
                                    &state,
                                    &format!("Zabbix · {}", s.name),
                                    &format!("{host}: {}", pr.name),
                                );
                            }
                        }
                    }
                    known.insert(s.id.clone(), ids);
                }
                state
                    .zabbix
                    .summary
                    .lock()
                    .await
                    .insert(s.id.clone(), p.clone());
                let _ = state.app.emit("zabbix://problems", &p);
            }
        }
    });
}
