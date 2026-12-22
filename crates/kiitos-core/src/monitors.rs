//! Monitors, check results, hourly rollups, events, observed sessions and
//! notification channels. The check configuration is opaque JSON here; the
//! app types it with `kiitos_monitor::CheckConfig`.

use kiitos_vault::UnlockedVault;
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use ts_rs::TS;

use crate::secrets::kind;
use crate::{CoreError, Db, Result, new_id, now_ms};

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Monitor {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub host_id: Option<String>,
    pub group_name: Option<String>,
    pub target: String,
    #[ts(type = "unknown")]
    pub config: serde_json::Value,
    pub has_secret: bool,
    pub interval_secs: i64,
    pub timeout_secs: i64,
    pub retries: i64,
    pub retry_interval_secs: i64,
    pub enabled: bool,
    pub paused_until: Option<i64>,
    pub reminder_minutes: Option<i64>,
    pub channel_ids: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct MonitorInput {
    pub name: String,
    pub host_id: Option<String>,
    pub group_name: Option<String>,
    /// `CheckConfig` JSON; its secret part is sent in `secret`.
    #[ts(type = "unknown")]
    pub config: serde_json::Value,
    pub secret: Option<String>,
    #[serde(default)]
    pub clear_secret: bool,
    pub interval_secs: i64,
    pub timeout_secs: i64,
    pub retries: i64,
    pub retry_interval_secs: i64,
    pub enabled: bool,
    pub reminder_minutes: Option<i64>,
    #[serde(default)]
    pub channel_ids: Vec<String>,
    /// Filled by the app from the config.
    #[serde(default)]
    #[ts(skip)]
    pub kind: String,
    #[serde(default)]
    #[ts(skip)]
    pub target: String,
}

#[derive(FromRow)]
struct MonitorRow {
    id: String,
    name: String,
    kind: String,
    host_id: Option<String>,
    group_name: Option<String>,
    target: String,
    config: String,
    secret_id: Option<String>,
    interval_secs: i64,
    timeout_secs: i64,
    retries: i64,
    retry_interval_secs: i64,
    enabled: bool,
    paused_until: Option<i64>,
    reminder_minutes: Option<i64>,
}

#[derive(Debug, Clone, Serialize, FromRow, TS)]
#[ts(export)]
pub struct CheckResultRow {
    pub ts_ms: i64,
    pub status: String,
    pub latency_ms: Option<f64>,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, FromRow, TS)]
#[ts(export)]
pub struct Rollup {
    pub hour_ts_ms: i64,
    pub up_count: i64,
    pub down_count: i64,
    pub degraded_count: i64,
    pub latency_avg: Option<f64>,
    pub latency_max: Option<f64>,
}

#[derive(Debug, Clone, Serialize, FromRow, TS)]
#[ts(export)]
pub struct MonitorEvent {
    pub monitor_id: String,
    pub ts_ms: i64,
    pub from_status: Option<String>,
    pub to_status: String,
    pub message: String,
    pub notified: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct NotificationChannel {
    pub id: String,
    /// `native`, `webhook` or `telegram`.
    pub kind: String,
    pub name: String,
    #[ts(type = "unknown")]
    pub config: serde_json::Value,
    pub has_secret: bool,
    pub enabled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ChannelInput {
    pub kind: String,
    pub name: String,
    #[ts(type = "unknown")]
    pub config: serde_json::Value,
    /// Webhook URL or Telegram bot token; `None` keeps the current one.
    pub secret: Option<String>,
    pub enabled: bool,
}

const MCOLS: &str =
    "id, name, kind, host_id, group_name, target, config, secret_id, interval_secs, timeout_secs,
    retries, retry_interval_secs, enabled, paused_until, reminder_minutes";

impl Db {
    async fn monitor_channels(&self, id: &str) -> Result<Vec<String>> {
        let rows: Vec<(String,)> =
            sqlx::query_as("SELECT channel_id FROM monitor_channel WHERE monitor_id = ?")
                .bind(id)
                .fetch_all(self.pool())
                .await?;
        Ok(rows.into_iter().map(|(c,)| c).collect())
    }

    fn to_monitor(r: MonitorRow, channel_ids: Vec<String>) -> Monitor {
        Monitor {
            id: r.id,
            name: r.name,
            kind: r.kind,
            host_id: r.host_id,
            group_name: r.group_name,
            target: r.target,
            config: serde_json::from_str(&r.config).unwrap_or(serde_json::Value::Null),
            has_secret: r.secret_id.is_some(),
            interval_secs: r.interval_secs,
            timeout_secs: r.timeout_secs,
            retries: r.retries,
            retry_interval_secs: r.retry_interval_secs,
            enabled: r.enabled,
            paused_until: r.paused_until,
            reminder_minutes: r.reminder_minutes,
            channel_ids,
        }
    }

    pub async fn list_monitors(&self) -> Result<Vec<Monitor>> {
        let rows = sqlx::query_as::<_, MonitorRow>(sqlx::AssertSqlSafe(format!(
            "SELECT {MCOLS} FROM monitor ORDER BY group_name, name COLLATE NOCASE"
        )))
        .fetch_all(self.pool())
        .await?;
        let links: Vec<(String, String)> =
            sqlx::query_as("SELECT monitor_id, channel_id FROM monitor_channel")
                .fetch_all(self.pool())
                .await?;
        Ok(rows
            .into_iter()
            .map(|r| {
                let ch = links
                    .iter()
                    .filter(|(m, _)| m == &r.id)
                    .map(|(_, c)| c.clone())
                    .collect();
                Self::to_monitor(r, ch)
            })
            .collect())
    }

    async fn monitor_row(&self, id: &str) -> Result<MonitorRow> {
        sqlx::query_as::<_, MonitorRow>(sqlx::AssertSqlSafe(format!(
            "SELECT {MCOLS} FROM monitor WHERE id = ?"
        )))
        .bind(id)
        .fetch_optional(self.pool())
        .await?
        .ok_or_else(|| CoreError::NotFound(format!("monitor {id}")))
    }

    pub async fn get_monitor(&self, id: &str) -> Result<Monitor> {
        let r = self.monitor_row(id).await?;
        let ch = self.monitor_channels(id).await?;
        Ok(Self::to_monitor(r, ch))
    }

    /// Decrypted secret of a monitor, if any.
    pub async fn monitor_secret(&self, vault: &UnlockedVault, id: &str) -> Result<Option<String>> {
        let r = self.monitor_row(id).await?;
        match r.secret_id {
            Some(s) => Ok(Some(
                String::from_utf8_lossy(&self.get_secret(vault, &s).await?).into_owned(),
            )),
            None => Ok(None),
        }
    }

    pub async fn save_monitor(
        &self,
        vault: &UnlockedVault,
        id: Option<&str>,
        input: MonitorInput,
    ) -> Result<Monitor> {
        if input.name.trim().is_empty() {
            return Err(CoreError::Invalid("name is required".into()));
        }
        if input.interval_secs < 10 || input.timeout_secs < 1 || input.retries < 0 {
            return Err(CoreError::Invalid(
                "interval >= 10 s, timeout >= 1 s".into(),
            ));
        }
        let existing = match id {
            Some(id) => Some(self.monitor_row(id).await?),
            None => None,
        };
        let (secret, created, stale) = self
            .stage_password(
                vault,
                existing.as_ref().and_then(|r| r.secret_id.clone()),
                input.secret.as_deref(),
                input.clear_secret,
                kind::MONITOR,
            )
            .await?;
        let mid = id.map(str::to_string).unwrap_or_else(new_id);
        let now = now_ms();
        let config = serde_json::to_string(&input.config)?;
        let written: Result<()> = async {
        if existing.is_some() {
            sqlx::query(
                "UPDATE monitor SET name=?, kind=?, host_id=?, group_name=?, target=?, config=?, secret_id=?, interval_secs=?,
                 timeout_secs=?, retries=?, retry_interval_secs=?, enabled=?, reminder_minutes=?, updated_at=? WHERE id=?",
            )
            .bind(input.name.trim())
            .bind(&input.kind)
            .bind(&input.host_id)
            .bind(input.group_name.as_deref().map(str::trim).filter(|g| !g.is_empty()))
            .bind(&input.target)
            .bind(config)
            .bind(&secret)
            .bind(input.interval_secs)
            .bind(input.timeout_secs)
            .bind(input.retries)
            .bind(input.retry_interval_secs)
            .bind(input.enabled)
            .bind(input.reminder_minutes)
            .bind(now)
            .bind(&mid)
            .execute(self.pool())
            .await?;
        } else {
            sqlx::query(
                "INSERT INTO monitor(id, name, kind, host_id, group_name, target, config, secret_id, interval_secs, timeout_secs,
                 retries, retry_interval_secs, enabled, reminder_minutes, created_at, updated_at)
                 VALUES(?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?)",
            )
            .bind(&mid)
            .bind(input.name.trim())
            .bind(&input.kind)
            .bind(&input.host_id)
            .bind(input.group_name.as_deref().map(str::trim).filter(|g| !g.is_empty()))
            .bind(&input.target)
            .bind(config)
            .bind(&secret)
            .bind(input.interval_secs)
            .bind(input.timeout_secs)
            .bind(input.retries)
            .bind(input.retry_interval_secs)
            .bind(input.enabled)
            .bind(input.reminder_minutes)
            .bind(now)
            .bind(now)
            .execute(self.pool())
            .await?;
        }
            Ok(())
        }
        .await;
        self.finish_password(written, created, stale).await?;
        sqlx::query("DELETE FROM monitor_channel WHERE monitor_id = ?")
            .bind(&mid)
            .execute(self.pool())
            .await?;
        for c in &input.channel_ids {
            sqlx::query(
                "INSERT OR IGNORE INTO monitor_channel(monitor_id, channel_id) VALUES(?, ?)",
            )
            .bind(&mid)
            .bind(c)
            .execute(self.pool())
            .await?;
        }
        self.get_monitor(&mid).await
    }

    pub async fn delete_monitor(&self, id: &str) -> Result<()> {
        let r = self.monitor_row(id).await?;
        sqlx::query("DELETE FROM monitor WHERE id = ?")
            .bind(id)
            .execute(self.pool())
            .await?;
        if let Some(s) = r.secret_id {
            self.delete_secret(&s).await?;
        }
        Ok(())
    }

    pub async fn set_monitor_enabled(&self, id: &str, enabled: bool) -> Result<()> {
        sqlx::query("UPDATE monitor SET enabled = ?, updated_at = ? WHERE id = ?")
            .bind(enabled)
            .bind(now_ms())
            .bind(id)
            .execute(self.pool())
            .await?;
        Ok(())
    }

    /// Maintenance window: silence alerts until `until_ms` (None clears it).
    pub async fn set_monitor_paused_until(&self, id: &str, until_ms: Option<i64>) -> Result<()> {
        sqlx::query("UPDATE monitor SET paused_until = ?, updated_at = ? WHERE id = ?")
            .bind(until_ms)
            .bind(now_ms())
            .bind(id)
            .execute(self.pool())
            .await?;
        Ok(())
    }

    // ------------------------------------------------------------ results

    pub async fn insert_result(
        &self,
        id: &str,
        ts_ms: i64,
        status: &str,
        latency: Option<f64>,
        message: &str,
    ) -> Result<()> {
        sqlx::query("INSERT INTO check_result(monitor_id, ts_ms, status, latency_ms, message) VALUES(?,?,?,?,?)")
            .bind(id)
            .bind(ts_ms)
            .bind(status)
            .bind(latency)
            .bind(message)
            .execute(self.pool())
            .await?;
        Ok(())
    }

    pub async fn results_since(
        &self,
        id: &str,
        from_ms: i64,
        limit: i64,
    ) -> Result<Vec<CheckResultRow>> {
        let mut rows = sqlx::query_as::<_, CheckResultRow>(
            "SELECT ts_ms, status, latency_ms, message FROM check_result WHERE monitor_id = ? AND ts_ms >= ?
             ORDER BY ts_ms DESC LIMIT ?",
        )
        .bind(id)
        .bind(from_ms)
        .bind(limit)
        .fetch_all(self.pool())
        .await?;
        rows.reverse();
        Ok(rows)
    }

    /// `(available, total)` results since `from_ms` (degraded counts as available).
    pub async fn result_counts(&self, id: &str, from_ms: i64) -> Result<(i64, i64)> {
        let (ok, total): (Option<i64>, i64) = sqlx::query_as(
            "SELECT SUM(status != 'down'), COUNT(*) FROM check_result WHERE monitor_id = ? AND ts_ms >= ?",
        )
        .bind(id)
        .bind(from_ms)
        .fetch_one(self.pool())
        .await?;
        Ok((ok.unwrap_or(0), total))
    }

    pub async fn last_result(&self, id: &str) -> Result<Option<CheckResultRow>> {
        Ok(sqlx::query_as::<_, CheckResultRow>(
            "SELECT ts_ms, status, latency_ms, message FROM check_result WHERE monitor_id = ? ORDER BY ts_ms DESC LIMIT 1",
        )
        .bind(id)
        .fetch_optional(self.pool())
        .await?)
    }

    pub async fn rollups_since(&self, id: &str, from_ms: i64) -> Result<Vec<Rollup>> {
        Ok(sqlx::query_as::<_, Rollup>(
            "SELECT hour_ts_ms, up_count, down_count, degraded_count, latency_avg, latency_max FROM check_rollup
             WHERE monitor_id = ? AND hour_ts_ms >= ? ORDER BY hour_ts_ms",
        )
        .bind(id)
        .bind(from_ms)
        .fetch_all(self.pool())
        .await?)
    }

    /// Aggregates finished hours into `check_rollup` and applies retention.
    pub async fn maintain_results(&self, raw_days: i64, rollup_days: i64) -> Result<()> {
        let now = now_ms();
        let hour = 3_600_000;
        let current_hour = now / hour * hour;
        sqlx::query(
            "INSERT OR REPLACE INTO check_rollup(monitor_id, hour_ts_ms, up_count, down_count, degraded_count, observed_ms,
             latency_avg, latency_max)
             SELECT monitor_id, (ts_ms / 3600000) * 3600000 AS h,
                    SUM(status = 'up'), SUM(status = 'down'), SUM(status = 'degraded'), 0,
                    AVG(latency_ms), MAX(latency_ms)
             FROM check_result WHERE ts_ms < ? GROUP BY monitor_id, h",
        )
        .bind(current_hour)
        .execute(self.pool())
        .await?;
        // Whole hours only, so a later rollup never rebuilds a partial hour.
        let raw_cutoff = (now - raw_days.max(1) * 86_400_000) / hour * hour;
        sqlx::query("DELETE FROM check_result WHERE ts_ms < ?")
            .bind(raw_cutoff)
            .execute(self.pool())
            .await?;
        sqlx::query("DELETE FROM check_rollup WHERE hour_ts_ms < ?")
            .bind(now - rollup_days.max(1) * 86_400_000)
            .execute(self.pool())
            .await?;
        sqlx::query("DELETE FROM monitor_event WHERE ts_ms < ?")
            .bind(now - rollup_days.max(1) * 86_400_000)
            .execute(self.pool())
            .await?;
        sqlx::query("DELETE FROM app_session WHERE ended_at_ms < ?")
            .bind(now - rollup_days.max(1) * 86_400_000)
            .execute(self.pool())
            .await?;
        Ok(())
    }

    // ------------------------------------------------------------ events

    pub async fn insert_event(
        &self,
        id: &str,
        from: Option<&str>,
        to: &str,
        message: &str,
        notified: bool,
    ) -> Result<()> {
        sqlx::query(
            "INSERT INTO monitor_event(monitor_id, ts_ms, from_status, to_status, message, notified) VALUES(?,?,?,?,?,?)",
        )
        .bind(id)
        .bind(now_ms())
        .bind(from)
        .bind(to)
        .bind(message)
        .bind(notified)
        .execute(self.pool())
        .await?;
        Ok(())
    }

    pub async fn list_events(
        &self,
        monitor_id: Option<&str>,
        limit: i64,
    ) -> Result<Vec<MonitorEvent>> {
        let q = match monitor_id {
            Some(m) => sqlx::query_as::<_, MonitorEvent>(
                "SELECT monitor_id, ts_ms, from_status, to_status, message, notified FROM monitor_event
                 WHERE monitor_id = ? ORDER BY ts_ms DESC LIMIT ?",
            )
            .bind(m)
            .bind(limit),
            None => sqlx::query_as::<_, MonitorEvent>(
                "SELECT monitor_id, ts_ms, from_status, to_status, message, notified FROM monitor_event
                 ORDER BY ts_ms DESC LIMIT ?",
            )
            .bind(limit),
        };
        Ok(q.fetch_all(self.pool()).await?)
    }

    // ------------------------------------------------------------ observed time

    /// Starts an observed interval and returns its id.
    pub async fn start_session(&self) -> Result<String> {
        let id = new_id();
        let now = now_ms();
        sqlx::query("INSERT INTO app_session(id, started_at_ms, ended_at_ms, kind) VALUES(?,?,?, 'running')")
            .bind(&id)
            .bind(now)
            .bind(now)
            .execute(self.pool())
            .await?;
        Ok(id)
    }

    pub async fn heartbeat_session(&self, id: &str) -> Result<()> {
        sqlx::query("UPDATE app_session SET ended_at_ms = ? WHERE id = ?")
            .bind(now_ms())
            .bind(id)
            .execute(self.pool())
            .await?;
        Ok(())
    }

    /// Observed intervals overlapping `[from, to)`.
    pub async fn sessions_between(&self, from: i64, to: i64) -> Result<Vec<(i64, i64)>> {
        Ok(sqlx::query_as(
            "SELECT started_at_ms, ended_at_ms FROM app_session WHERE ended_at_ms >= ? AND started_at_ms < ?
             ORDER BY started_at_ms",
        )
        .bind(from)
        .bind(to)
        .fetch_all(self.pool())
        .await?)
    }

    // ------------------------------------------------------------ channels

    pub async fn list_channels(&self) -> Result<Vec<NotificationChannel>> {
        let rows: Vec<(String, String, String, String, Option<String>, bool)> = sqlx::query_as(
            "SELECT id, kind, name, config, secret_id, enabled FROM notification_channel ORDER BY name COLLATE NOCASE",
        )
        .fetch_all(self.pool())
        .await?;
        Ok(rows
            .into_iter()
            .map(
                |(id, kind, name, config, secret, enabled)| NotificationChannel {
                    id,
                    kind,
                    name,
                    config: serde_json::from_str(&config).unwrap_or(serde_json::Value::Null),
                    has_secret: secret.is_some(),
                    enabled,
                },
            )
            .collect())
    }

    pub async fn channel_secret(&self, vault: &UnlockedVault, id: &str) -> Result<Option<String>> {
        let row: Option<(Option<String>,)> =
            sqlx::query_as("SELECT secret_id FROM notification_channel WHERE id = ?")
                .bind(id)
                .fetch_optional(self.pool())
                .await?;
        match row.and_then(|(s,)| s) {
            Some(s) => Ok(Some(
                String::from_utf8_lossy(&self.get_secret(vault, &s).await?).into_owned(),
            )),
            None => Ok(None),
        }
    }

    pub async fn save_channel(
        &self,
        vault: &UnlockedVault,
        id: Option<&str>,
        input: ChannelInput,
    ) -> Result<NotificationChannel> {
        if !matches!(input.kind.as_str(), "native" | "webhook" | "telegram") {
            return Err(CoreError::Invalid(format!("channel kind {}", input.kind)));
        }
        let cid = id.map(str::to_string).unwrap_or_else(new_id);
        let current: Option<(Option<String>,)> = match id {
            Some(i) => {
                sqlx::query_as("SELECT secret_id FROM notification_channel WHERE id = ?")
                    .bind(i)
                    .fetch_optional(self.pool())
                    .await?
            }
            None => None,
        };
        let mut secret = current.and_then(|(s,)| s);
        if let Some(v) = input.secret.as_deref().filter(|v| !v.is_empty()) {
            secret = Some(
                self.upsert_secret(vault, secret.as_deref(), kind::CHANNEL, v.as_bytes())
                    .await?,
            );
        }
        let now = now_ms();
        sqlx::query(
            "INSERT INTO notification_channel(id, kind, name, config, secret_id, enabled, created_at, updated_at)
             VALUES(?,?,?,?,?,?,?,?)
             ON CONFLICT(id) DO UPDATE SET kind=excluded.kind, name=excluded.name, config=excluded.config,
             secret_id=excluded.secret_id, enabled=excluded.enabled, updated_at=excluded.updated_at",
        )
        .bind(&cid)
        .bind(&input.kind)
        .bind(input.name.trim())
        .bind(serde_json::to_string(&input.config)?)
        .bind(&secret)
        .bind(input.enabled)
        .bind(now)
        .bind(now)
        .execute(self.pool())
        .await?;
        self.list_channels()
            .await?
            .into_iter()
            .find(|c| c.id == cid)
            .ok_or_else(|| CoreError::NotFound(cid.clone()))
    }

    pub async fn delete_channel(&self, id: &str) -> Result<()> {
        let row: Option<(Option<String>,)> =
            sqlx::query_as("SELECT secret_id FROM notification_channel WHERE id = ?")
                .bind(id)
                .fetch_optional(self.pool())
                .await?;
        sqlx::query("DELETE FROM notification_channel WHERE id = ?")
            .bind(id)
            .execute(self.pool())
            .await?;
        if let Some(s) = row.and_then(|(s,)| s) {
            self.delete_secret(&s).await?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use kiitos_vault::KdfParams;

    fn input(name: &str) -> MonitorInput {
        MonitorInput {
            name: name.into(),
            host_id: None,
            group_name: Some("Producción".into()),
            config: serde_json::json!({"kind": "tcp", "host": "10.0.0.1", "port": 22}),
            secret: Some("community".into()),
            clear_secret: false,
            interval_secs: 60,
            timeout_secs: 10,
            retries: 1,
            retry_interval_secs: 20,
            enabled: true,
            reminder_minutes: None,
            channel_ids: vec![],
            kind: "tcp".into(),
            target: "10.0.0.1:22".into(),
        }
    }

    #[tokio::test]
    async fn monitors_results_rollups_and_channels() {
        let db = Db::memory().await.unwrap();
        let v = db
            .create_vault(b"pw", KdfParams::insecure_for_tests())
            .await
            .unwrap();
        let ch = db
            .save_channel(
                &v,
                None,
                ChannelInput {
                    kind: "webhook".into(),
                    name: "Hook".into(),
                    config: serde_json::json!({}),
                    secret: Some("https://hooks.example.com/x".into()),
                    enabled: true,
                },
            )
            .await
            .unwrap();
        assert!(ch.has_secret);
        let mut i = input("SSH web-01");
        i.channel_ids = vec![ch.id.clone()];
        let m = db.save_monitor(&v, None, i).await.unwrap();
        assert_eq!(m.channel_ids, vec![ch.id.clone()]);
        assert_eq!(
            db.monitor_secret(&v, &m.id).await.unwrap().as_deref(),
            Some("community")
        );
        assert!(
            db.save_monitor(
                &v,
                None,
                MonitorInput {
                    interval_secs: 1,
                    ..input("x")
                }
            )
            .await
            .is_err()
        );

        let old = now_ms() - 3 * 3_600_000;
        db.insert_result(&m.id, old, "up", Some(10.0), "")
            .await
            .unwrap();
        db.insert_result(&m.id, old + 1000, "down", None, "x")
            .await
            .unwrap();
        db.insert_result(&m.id, now_ms(), "up", Some(5.0), "")
            .await
            .unwrap();
        db.maintain_results(30, 365).await.unwrap();
        let r = db.rollups_since(&m.id, 0).await.unwrap();
        assert_eq!(r.len(), 1);
        assert_eq!((r[0].up_count, r[0].down_count), (1, 1));
        assert_eq!(db.results_since(&m.id, 0, 100).await.unwrap().len(), 3);
        assert_eq!(db.last_result(&m.id).await.unwrap().unwrap().status, "up");

        db.insert_event(&m.id, Some("up"), "down", "x", true)
            .await
            .unwrap();
        assert_eq!(db.list_events(None, 10).await.unwrap().len(), 1);
        let s = db.start_session().await.unwrap();
        db.heartbeat_session(&s).await.unwrap();
        assert_eq!(db.sessions_between(0, now_ms() + 1).await.unwrap().len(), 1);

        db.delete_channel(&ch.id).await.unwrap();
        assert!(db.get_monitor(&m.id).await.unwrap().channel_ids.is_empty());
        db.delete_monitor(&m.id).await.unwrap();
        assert!(db.list_monitors().await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn retention_never_rebuilds_partial_hours() {
        let db = Db::memory().await.unwrap();
        let v = db
            .create_vault(b"pw", KdfParams::insecure_for_tests())
            .await
            .unwrap();
        let m = db.save_monitor(&v, None, input("m")).await.unwrap();
        let hour = 3_600_000;
        let boundary = (now_ms() - 86_400_000) / hour * hour;
        db.insert_result(&m.id, boundary + 1, "up", Some(1.0), "")
            .await
            .unwrap();
        db.insert_result(&m.id, boundary + hour - 1, "down", None, "")
            .await
            .unwrap();
        db.maintain_results(1, 365).await.unwrap();
        db.maintain_results(1, 365).await.unwrap();
        let r = db.rollups_since(&m.id, boundary).await.unwrap();
        assert_eq!((r[0].up_count, r[0].down_count), (1, 1));
    }
}
