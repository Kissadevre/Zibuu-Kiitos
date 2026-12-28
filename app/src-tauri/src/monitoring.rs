//! Monitoring engine: runs while the app is open (docs/adr/0002-sin-daemon.md).

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use kiitos_core::monitors::Monitor;
use kiitos_core::now_ms;
use kiitos_monitor::checks::CheckConfig;
use kiitos_monitor::notify::{Alert, ChannelConfig};
use kiitos_monitor::{CheckOutcome, CheckStatus, SshRunner};
use serde::Serialize;
use tauri::Emitter;
use tokio::sync::{Mutex, Semaphore};
use ts_rs::TS;

use crate::settings::MONITORING;
use crate::state::AppState;

/// Live state of one monitor (memory only).
#[derive(Debug, Clone, Default)]
pub struct Live {
    pub next_due: i64,
    pub running: bool,
    pub failures: i64,
    /// Last stored status (`up`, `down`, `degraded`).
    pub status: Option<String>,
    pub last_alert_at: i64,
}

#[derive(Default)]
pub struct Engine {
    pub live: Mutex<HashMap<String, Live>>,
    /// Decrypted secrets kept while the app runs (filled when unlocked).
    pub secrets: Mutex<HashMap<String, String>>,
    pub channel_secrets: Mutex<HashMap<String, String>>,
}

#[derive(Debug, Clone, Serialize, TS)]
#[ts(export)]
pub struct MonitorResultEvent {
    pub monitor_id: String,
    pub ts_ms: i64,
    /// `up`, `down`, `degraded` or `pending` (failed, retrying).
    pub status: String,
    pub latency_ms: Option<f64>,
    pub message: String,
}

fn ssh_runner(state: Arc<AppState>) -> SshRunner {
    Arc::new(move |host_id: String, command: String| {
        let state = state.clone();
        Box::pin(async move {
            let conn = crate::connect::connection(&state, &host_id)
                .await
                .map_err(|e| e.to_string())?;
            let out = conn
                .exec(&command, 64 * 1024)
                .await
                .map_err(|e| e.to_string())?;
            Ok((out.exit_code, format!("{}{}", out.stdout, out.stderr)))
        })
    })
}

async fn load_secret(state: &AppState, m: &Monitor) -> Option<String> {
    if !m.has_secret {
        return None;
    }
    if let Some(s) = state.engine.secrets.lock().await.get(&m.id) {
        return Some(s.clone());
    }
    let vault = state.vault_if_unlocked().await?;
    let s = state
        .db
        .monitor_secret(&vault, &m.id)
        .await
        .ok()
        .flatten()?;
    state
        .engine
        .secrets
        .lock()
        .await
        .insert(m.id.clone(), s.clone());
    Some(s)
}

/// Retries later without storing a result.
async fn skip(state: &AppState, id: &str) -> Option<CheckOutcome> {
    if let Some(l) = state.engine.live.lock().await.get_mut(id) {
        l.running = false;
        l.next_due = now_ms() + 30_000;
    }
    None
}

/// Runs one monitor now and processes the outcome.
pub async fn run_monitor(state: Arc<AppState>, m: Monitor) -> Option<CheckOutcome> {
    let Ok(mut cfg) = serde_json::from_value::<CheckConfig>(m.config.clone()) else {
        tracing::warn!("monitor {} has an invalid config", m.id);
        return None;
    };
    match load_secret(&state, &m).await {
        Some(secret) => cfg.put_secret(&secret),
        // Credentials are in the locked vault: wait instead of recording a
        // false outage.
        None if m.has_secret => return skip(&state, &m.id).await,
        None => {}
    }
    if let CheckConfig::SshCommand { host_id, .. } = &cfg
        && state.vault_if_unlocked().await.is_none()
        && !state.connections.lock().await.contains_key(host_id)
    {
        return skip(&state, &m.id).await;
    }
    let timeout = Duration::from_secs(u64::try_from(m.timeout_secs.max(1)).unwrap_or(10));
    let runner = ssh_runner(state.clone());
    let outcome = kiitos_monitor::run_check(&cfg, timeout, Some(&runner)).await;
    if !state.module_enabled(MONITORING).await {
        // Turned off during the check: no result, no alert.
        return skip(&state, &m.id).await;
    }
    process(&state, &m, &outcome).await;
    Some(outcome)
}

async fn process(state: &Arc<AppState>, m: &Monitor, o: &CheckOutcome) {
    let now = now_ms();
    let (prev, failures) = {
        let mut live = state.engine.live.lock().await;
        let l = live.entry(m.id.clone()).or_default();
        l.running = false;
        if o.status == CheckStatus::Down {
            l.failures += 1;
        } else {
            l.failures = 0;
        }
        (l.status.clone(), l.failures)
    };
    // Retries: a failure is confirmed only after `retries` extra attempts.
    if o.status == CheckStatus::Down && failures <= m.retries {
        let mut live = state.engine.live.lock().await;
        if let Some(l) = live.get_mut(&m.id) {
            l.next_due = now + m.retry_interval_secs.max(5) * 1000;
        }
        let _ = state.app.emit(
            "monitor://result",
            MonitorResultEvent {
                monitor_id: m.id.clone(),
                ts_ms: now,
                status: "pending".into(),
                latency_ms: o.latency_ms,
                message: o.message.clone(),
            },
        );
        return;
    }
    let status = o.status.as_str();
    let _ = state
        .db
        .insert_result(&m.id, now, status, o.latency_ms, &o.message)
        .await;
    let _ = state.app.emit(
        "monitor://result",
        MonitorResultEvent {
            monitor_id: m.id.clone(),
            ts_ms: now,
            status: status.into(),
            latency_ms: o.latency_ms,
            message: o.message.clone(),
        },
    );
    let changed = prev.as_deref() != Some(status);
    let silenced = m.paused_until.is_some_and(|p| p > now);
    let mut notify = changed && prev.is_some();
    if !changed && status == "down" && !silenced {
        // Reminder while still down.
        let last = state
            .engine
            .live
            .lock()
            .await
            .get(&m.id)
            .map(|l| l.last_alert_at)
            .unwrap_or(0);
        if let Some(mins) = m.reminder_minutes.filter(|m| *m > 0)
            && now - last >= mins * 60_000
        {
            notify = true;
        }
    }
    if changed {
        let _ = state
            .db
            .insert_event(
                &m.id,
                prev.as_deref(),
                status,
                &o.message,
                notify && !silenced,
            )
            .await;
    }
    {
        let mut live = state.engine.live.lock().await;
        if let Some(l) = live.get_mut(&m.id) {
            l.status = Some(status.to_string());
            l.next_due = now + m.interval_secs.max(10) * 1000;
            if notify && !silenced {
                l.last_alert_at = now;
            }
        }
    }
    if notify && !silenced {
        let alert = Alert {
            monitor: m.name.clone(),
            target: m.target.clone(),
            status: status.into(),
            previous: prev,
            message: o.message.clone(),
            timestamp: kiitos_core::rfc3339(now),
        };
        send_alert(state, m, &alert).await;
    }
}

async fn send_alert(state: &Arc<AppState>, m: &Monitor, alert: &Alert) {
    let channels = state.db.list_channels().await.unwrap_or_default();
    let selected: Vec<_> = channels
        .into_iter()
        .filter(|c| c.enabled && m.channel_ids.contains(&c.id))
        .collect();
    // Native notification always when no channel is configured.
    if selected.is_empty() || selected.iter().any(|c| c.kind == "native") {
        native(
            state,
            &format!("{} — {}", alert.monitor, status_label(&alert.status)),
            &alert.message,
        );
    }
    for c in selected.into_iter().filter(|c| c.kind != "native") {
        let secret = channel_secret(state, &c.id).await;
        let cfg: ChannelConfig = serde_json::from_value(c.config.clone()).unwrap_or_default();
        let res = match (c.kind.as_str(), secret) {
            ("webhook", Some(url)) => kiitos_monitor::notify::webhook(&url, &cfg, alert).await,
            ("telegram", Some(token)) => {
                kiitos_monitor::notify::telegram(&token, &cfg, &alert.text()).await
            }
            _ => Err("canal sin configurar o bóveda bloqueada".into()),
        };
        if let Err(e) = res {
            tracing::warn!("alert channel {} failed: {e}", c.name);
        }
    }
}

pub async fn channel_secret(state: &AppState, id: &str) -> Option<String> {
    if let Some(s) = state.engine.channel_secrets.lock().await.get(id) {
        return Some(s.clone());
    }
    let vault = state.vault_if_unlocked().await?;
    let s = state.db.channel_secret(&vault, id).await.ok().flatten()?;
    state
        .engine
        .channel_secrets
        .lock()
        .await
        .insert(id.to_string(), s.clone());
    Some(s)
}

pub fn status_label(s: &str) -> &'static str {
    match s {
        "up" => "Arriba",
        "degraded" => "Degradado",
        _ => "Caído",
    }
}

pub fn native(state: &AppState, title: &str, body: &str) {
    use tauri_plugin_notification::NotificationExt;
    let _ = state
        .app
        .notification()
        .builder()
        .title(title)
        .body(body)
        .show();
}

/// Starts the scheduler, the observed-time heartbeat and maintenance.
pub fn spawn(state: Arc<AppState>) {
    tauri::async_runtime::spawn(async move {
        let mut session = None;
        let mut was_on = false;
        let mut last_tick = now_ms();
        let mut last_heartbeat = 0;
        let mut last_maintenance = 0;
        let mut last_tooltip = String::new();
        // Restore the last known status so the first result does not alert spuriously.
        if let Ok(monitors) = state.db.list_monitors().await {
            let mut live = state.engine.live.lock().await;
            for m in monitors {
                let status = state
                    .db
                    .last_result(&m.id)
                    .await
                    .ok()
                    .flatten()
                    .map(|r| r.status);
                // Stagger first checks over a few seconds.
                let jitter = i64::from(
                    u8::try_from(m.id.bytes().map(u32::from).sum::<u32>() % 200).unwrap_or(0),
                ) * 25;
                live.insert(
                    m.id.clone(),
                    Live {
                        status,
                        next_due: now_ms() + jitter,
                        ..Default::default()
                    },
                );
            }
        }
        loop {
            tokio::time::sleep(Duration::from_secs(1)).await;
            let now = now_ms();
            let on = state.module_enabled(MONITORING).await;
            if on && !was_on {
                // First tick or turned on again: observed time starts here.
                session = state.db.start_session().await.ok();
                last_heartbeat = now;
            } else if !on {
                if let Some(s) = session.take() {
                    let _ = state.db.heartbeat_session(&s).await;
                }
                state.engine.secrets.lock().await.clear();
                state.engine.channel_secrets.lock().await.clear();
            }
            was_on = on;
            if on && now - last_tick > 120_000 {
                // Suspended: close the observed interval and start a new one.
                session = state.db.start_session().await.ok();
                let mut live = state.engine.live.lock().await;
                for l in live.values_mut() {
                    l.next_due = now + 2000;
                }
            }
            last_tick = now;
            if now - last_heartbeat >= 30_000 {
                if let Some(s) = &session {
                    let _ = state.db.heartbeat_session(s).await;
                }
                last_heartbeat = now;
            }
            let settings = state.settings().await;
            if now - last_maintenance >= 3_600_000 {
                let _ = state
                    .db
                    .maintain_results(
                        i64::from(settings.check_retention_days),
                        i64::from(settings.rollup_retention_days),
                    )
                    .await;
                last_maintenance = now;
            }
            if !on {
                if last_tooltip != "Kiitos" {
                    crate::tray::set_tooltip(&state.app, "Kiitos");
                    last_tooltip = "Kiitos".into();
                }
                continue;
            }
            let Ok(monitors) = state.db.list_monitors().await else {
                continue;
            };
            let semaphore = state.monitor_semaphore(settings.monitor_concurrency).await;
            for m in monitors.into_iter().filter(|m| m.enabled) {
                let due = {
                    let mut live = state.engine.live.lock().await;
                    let l = live.entry(m.id.clone()).or_insert_with(|| Live {
                        next_due: now,
                        ..Default::default()
                    });
                    if !l.running && l.next_due <= now {
                        l.running = true;
                        l.next_due = now + m.interval_secs.max(10) * 1000;
                        true
                    } else {
                        false
                    }
                };
                if due {
                    let (st, sem) = (state.clone(), semaphore.clone());
                    tauri::async_runtime::spawn(async move {
                        let _permit = sem.acquire_owned().await;
                        let id = m.id.clone();
                        // It may have been turned off while queued.
                        if !st.module_enabled(MONITORING).await {
                            skip(&st, &id).await;
                            return;
                        }
                        if run_monitor(st.clone(), m).await.is_none()
                            && let Some(l) = st.engine.live.lock().await.get_mut(&id)
                        {
                            l.running = false;
                        }
                    });
                }
            }
            // Tray tooltip with the summary.
            let (up, total) = {
                let live = state.engine.live.lock().await;
                let total = live.values().filter(|l| l.status.is_some()).count();
                let up = live
                    .values()
                    .filter(|l| l.status.as_deref() == Some("up"))
                    .count();
                (up, total)
            };
            let tip = if total == 0 {
                "Kiitos".to_string()
            } else {
                format!("Kiitos — {up}/{total} arriba")
            };
            if tip != last_tooltip {
                crate::tray::set_tooltip(&state.app, &tip);
                last_tooltip = tip;
            }
        }
    });
}

/// Shared semaphore sized from the settings.
pub fn semaphore(n: u32) -> Arc<Semaphore> {
    Arc::new(Semaphore::new(
        usize::try_from(n.clamp(1, 256)).unwrap_or(16),
    ))
}
