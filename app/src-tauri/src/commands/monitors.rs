//! Monitoring commands.

use std::sync::Arc;

use kiitos_core::monitors::{
    ChannelInput, CheckResultRow, Monitor, MonitorEvent, MonitorInput, NotificationChannel, Rollup,
};
use kiitos_core::now_ms;
use kiitos_monitor::checks::CheckConfig;
use kiitos_monitor::uptime::{Observed, Sample, UptimeStats, compute};
use kiitos_monitor::{CheckOutcome, notify};
use serde::Serialize;
use tauri::State;
use ts_rs::TS;

use crate::error::{AppError, AppResult};
use crate::state::AppState;

type S<'a> = State<'a, Arc<AppState>>;

const DAY: i64 = 86_400_000;

#[derive(Serialize, TS)]
#[ts(export)]
pub struct MonitorSummary {
    pub monitor: Monitor,
    /// `up`, `down`, `degraded`, `pending` (no data yet) or `paused`.
    pub status: String,
    pub last: Option<CheckResultRow>,
    /// Last checks (oldest first) for the status bar.
    pub recent: Vec<CheckResultRow>,
    pub uptime_24h: UptimeStats,
    pub uptime_7d: UptimeStats,
    pub uptime_30d: UptimeStats,
}

#[derive(Serialize, TS)]
#[ts(export)]
pub struct MonitorDetail {
    pub summary: MonitorSummary,
    /// Raw results in the range (≤ 30 days).
    pub results: Vec<CheckResultRow>,
    /// Hourly rollups (older ranges).
    pub rollups: Vec<Rollup>,
    pub events: Vec<MonitorEvent>,
    /// Observed intervals `[start, end]` in the range (for gaps in charts).
    pub observed: Vec<[i64; 2]>,
}

async fn stats(
    state: &AppState,
    m: &Monitor,
    from: i64,
    to: i64,
    observed: &[Observed],
) -> UptimeStats {
    let interval = m.interval_secs * 1000;
    if to - from <= DAY {
        let rows = state
            .db
            .results_since(&m.id, from, 100_000)
            .await
            .unwrap_or_default();
        let samples: Vec<Sample> = rows
            .iter()
            .map(|r| Sample {
                ts_ms: r.ts_ms,
                up: r.status != "down",
            })
            .collect();
        compute(&samples, observed, from, to, interval)
    } else {
        // Longer ranges: count-based in SQL (raw results up to 30 days,
        // hourly rollups beyond), so no sample is left out.
        let base = compute(&[], observed, from, to, interval);
        let (mut up, mut total) = if to - from <= 30 * DAY {
            state.db.result_counts(&m.id, from).await.unwrap_or((0, 0))
        } else {
            (0, 0)
        };
        if to - from > 30 * DAY {
            let rolls = state
                .db
                .rollups_since(&m.id, from)
                .await
                .unwrap_or_default();
            up = rolls.iter().map(|r| r.up_count + r.degraded_count).sum();
            total = rolls
                .iter()
                .map(|r| r.up_count + r.degraded_count + r.down_count)
                .sum();
        }
        #[allow(clippy::cast_precision_loss)]
        UptimeStats {
            uptime: (total > 0).then(|| up as f64 * 100.0 / total as f64),
            coverage: base.coverage,
        }
    }
}

async fn summary(state: &AppState, m: Monitor) -> MonitorSummary {
    let now = now_ms();
    let observed: Vec<Observed> = state
        .db
        .sessions_between(now - 30 * DAY, now + 1)
        .await
        .unwrap_or_default()
        .into_iter()
        .map(|(start, end)| Observed { start, end })
        .collect();
    let recent = state
        .db
        .results_since(&m.id, now - 7 * DAY, 40)
        .await
        .unwrap_or_default();
    let last = recent.last().cloned();
    let paused = !m.enabled;
    let status = if paused {
        "paused".to_string()
    } else {
        last.as_ref()
            .map_or_else(|| "pending".to_string(), |r| r.status.clone())
    };
    MonitorSummary {
        uptime_24h: stats(state, &m, now - DAY, now, &observed).await,
        uptime_7d: stats(state, &m, now - 7 * DAY, now, &observed).await,
        uptime_30d: stats(state, &m, now - 30 * DAY, now, &observed).await,
        monitor: m,
        status,
        last,
        recent,
    }
}

#[tauri::command]
pub async fn monitors_list(state: S<'_>) -> AppResult<Vec<MonitorSummary>> {
    state.vault().await?;
    let mut out = Vec::new();
    for m in state.db.list_monitors().await? {
        out.push(summary(&state, m).await);
    }
    Ok(out)
}

/// Detail for a range in days (1, 7, 30, 90, 365).
#[tauri::command]
pub async fn monitor_detail(state: S<'_>, id: String, days: i64) -> AppResult<MonitorDetail> {
    state.vault().await?;
    let m = state.db.get_monitor(&id).await?;
    let now = now_ms();
    let from = now - days.clamp(1, 365) * DAY;
    let results = if days <= 30 {
        state.db.results_since(&id, from, 50_000).await?
    } else {
        Vec::new()
    };
    let rollups = if days > 1 {
        state.db.rollups_since(&id, from).await?
    } else {
        Vec::new()
    };
    let events = state.db.list_events(Some(&id), 200).await?;
    let observed = state
        .db
        .sessions_between(from, now + 1)
        .await?
        .into_iter()
        .map(|(a, b)| [a, b])
        .collect();
    Ok(MonitorDetail {
        summary: summary(&state, m).await,
        results,
        rollups,
        events,
        observed,
    })
}

fn prepare(mut input: MonitorInput) -> AppResult<MonitorInput> {
    let mut cfg: CheckConfig = serde_json::from_value(input.config.clone())
        .map_err(|e| AppError::coded("invalid", format!("config: {e}")))?;
    if let Some(secret) = cfg.take_secret() {
        // Secret typed in the form travels inside the config; keep it out of the DB row.
        input.secret = Some(secret);
    }
    if let CheckConfig::SshCommand { host_id, .. } = &cfg {
        input.host_id = Some(host_id.clone());
    }
    input.kind = cfg.kind().to_string();
    input.target = cfg.target();
    input.config =
        serde_json::to_value(&cfg).map_err(|e| AppError::coded("json", e.to_string()))?;
    Ok(input)
}

#[tauri::command]
pub async fn monitor_save(
    state: S<'_>,
    id: Option<String>,
    input: MonitorInput,
) -> AppResult<Monitor> {
    let v = state.vault().await?;
    let input = prepare(input)?;
    let m = state.db.save_monitor(&v, id.as_deref(), input).await?;
    state.engine.secrets.lock().await.remove(&m.id);
    if let Some(l) = state.engine.live.lock().await.get_mut(&m.id) {
        l.next_due = now_ms();
    }
    Ok(m)
}

#[tauri::command]
pub async fn monitor_delete(state: S<'_>, id: String) -> AppResult<()> {
    state.vault().await?;
    state.engine.live.lock().await.remove(&id);
    state.engine.secrets.lock().await.remove(&id);
    Ok(state.db.delete_monitor(&id).await?)
}

#[tauri::command]
pub async fn monitor_set_enabled(state: S<'_>, id: String, enabled: bool) -> AppResult<()> {
    state.vault().await?;
    state.db.set_monitor_enabled(&id, enabled).await?;
    if enabled && let Some(l) = state.engine.live.lock().await.get_mut(&id) {
        l.next_due = now_ms();
    }
    Ok(())
}

/// Maintenance window: no alerts for `minutes` (0 clears it).
#[tauri::command]
pub async fn monitor_maintenance(state: S<'_>, id: String, minutes: i64) -> AppResult<()> {
    state.vault().await?;
    let until = (minutes > 0).then(|| now_ms() + minutes * 60_000);
    Ok(state.db.set_monitor_paused_until(&id, until).await?)
}

#[tauri::command]
pub async fn monitor_check_now(state: S<'_>, id: String) -> AppResult<Option<CheckOutcome>> {
    state.vault().await?;
    let m = state.db.get_monitor(&id).await?;
    // Same guard as the scheduler: never two checks of one monitor at once.
    {
        let mut live = state.engine.live.lock().await;
        let l = live.entry(m.id.clone()).or_default();
        if l.running {
            return Err(AppError::coded("busy", "check already running"));
        }
        l.running = true;
    }
    let out = crate::monitoring::run_monitor(state.inner().clone(), m).await;
    if out.is_none()
        && let Some(l) = state.engine.live.lock().await.get_mut(&id)
    {
        l.running = false;
    }
    Ok(out)
}

/// Runs a configuration once without saving it (form "Probar").
#[tauri::command]
pub async fn monitor_test(
    state: S<'_>,
    config: serde_json::Value,
    timeout_secs: u64,
) -> AppResult<CheckOutcome> {
    state.vault().await?;
    let cfg: CheckConfig = serde_json::from_value(config)
        .map_err(|e| AppError::coded("invalid", format!("config: {e}")))?;
    let st = state.inner().clone();
    let runner: kiitos_monitor::SshRunner = Arc::new(move |host_id, command| {
        let st = st.clone();
        Box::pin(async move {
            let conn = crate::connect::connection(&st, &host_id)
                .await
                .map_err(|e| e.to_string())?;
            let out = conn
                .exec(&command, 64 * 1024)
                .await
                .map_err(|e| e.to_string())?;
            Ok((out.exit_code, format!("{}{}", out.stdout, out.stderr)))
        })
    });
    Ok(kiitos_monitor::run_check(
        &cfg,
        std::time::Duration::from_secs(timeout_secs.clamp(1, 120)),
        Some(&runner),
    )
    .await)
}

#[tauri::command]
pub async fn monitor_events(state: S<'_>, limit: Option<i64>) -> AppResult<Vec<MonitorEvent>> {
    state.vault().await?;
    Ok(state.db.list_events(None, limit.unwrap_or(200)).await?)
}

#[tauri::command]
pub async fn channels_list(state: S<'_>) -> AppResult<Vec<NotificationChannel>> {
    state.vault().await?;
    Ok(state.db.list_channels().await?)
}

#[tauri::command]
pub async fn channel_save(
    state: S<'_>,
    id: Option<String>,
    input: ChannelInput,
) -> AppResult<NotificationChannel> {
    let v = state.vault().await?;
    let c = state.db.save_channel(&v, id.as_deref(), input).await?;
    state.engine.channel_secrets.lock().await.remove(&c.id);
    Ok(c)
}

#[tauri::command]
pub async fn channel_delete(state: S<'_>, id: String) -> AppResult<()> {
    state.vault().await?;
    state.engine.channel_secrets.lock().await.remove(&id);
    Ok(state.db.delete_channel(&id).await?)
}

/// Sends a test alert through a channel.
#[tauri::command]
pub async fn channel_test(state: S<'_>, id: String) -> AppResult<()> {
    state.vault().await?;
    let c = state
        .db
        .list_channels()
        .await?
        .into_iter()
        .find(|c| c.id == id)
        .ok_or_else(|| AppError::coded("not_found", "channel"))?;
    let alert = notify::Alert {
        monitor: "Kiitos".into(),
        target: kiitos_i18n::t!("monitor.test_target"),
        status: "up".into(),
        previous: None,
        message: kiitos_i18n::t!("monitor.test"),
        timestamp: String::new(),
    };
    if c.kind == "native" {
        crate::monitoring::native(&state, "Kiitos", &alert.message);
        return Ok(());
    }
    let secret = crate::monitoring::channel_secret(&state, &c.id)
        .await
        .ok_or_else(|| AppError::coded("invalid", "channel without secret"))?;
    let cfg: notify::ChannelConfig = serde_json::from_value(c.config).unwrap_or_default();
    let res = match c.kind.as_str() {
        "webhook" => notify::webhook(&secret, &cfg, &alert).await,
        _ => notify::telegram(&secret, &cfg, &alert.text()).await,
    };
    res.map_err(|e| AppError::coded("channel_failed", e))
}
