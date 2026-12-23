//! Local log of actions that change something on a server (ADR 0010).

use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use ts_rs::TS;

use crate::{Db, Result, new_id, now_ms};

/// Entries older than this are pruned.
pub const RETENTION_MS: i64 = 90 * 24 * 60 * 60 * 1000;
/// At most this many entries are kept.
pub const MAX_ENTRIES: i64 = 10_000;
/// Longest detail stored (error messages, command names).
const MAX_DETAIL: usize = 2000;

#[derive(Debug, Clone, Serialize, FromRow, TS)]
#[ts(export)]
pub struct AuditEntry {
    pub id: String,
    pub ts: i64,
    pub host_id: Option<String>,
    pub host_name: String,
    pub module: String,
    pub action: String,
    pub target: String,
    pub ok: bool,
    pub detail: String,
}

/// What to record. `detail` must never contain secrets or file contents.
#[derive(Debug, Clone, Default)]
pub struct AuditInput<'a> {
    pub host_id: Option<&'a str>,
    pub module: &'a str,
    pub action: &'a str,
    pub target: &'a str,
    pub ok: bool,
    pub detail: &'a str,
}

#[derive(Debug, Clone, Default, Deserialize, TS)]
#[ts(export)]
pub struct AuditFilter {
    pub host_id: Option<String>,
    pub module: Option<String>,
    /// `Some(false)`: only failures.
    pub ok: Option<bool>,
    /// Text in action, target or detail.
    pub text: Option<String>,
    pub limit: Option<i64>,
}

fn clip(s: &str) -> String {
    if s.len() <= MAX_DETAIL {
        return s.to_string();
    }
    let mut end = MAX_DETAIL;
    while !s.is_char_boundary(end) {
        end -= 1;
    }
    format!("{}…", &s[..end])
}

impl Db {
    /// Records an action and prunes old entries.
    pub async fn audit(&self, e: AuditInput<'_>) -> Result<()> {
        let host_name = match e.host_id {
            Some(id) => sqlx::query_as::<_, (String,)>("SELECT name FROM host WHERE id = ?")
                .bind(id)
                .fetch_optional(self.pool())
                .await?
                .map(|(n,)| n)
                .unwrap_or_default(),
            None => String::new(),
        };
        sqlx::query(
            "INSERT INTO audit_log(id, ts, host_id, host_name, module, action, target, ok, detail)
             VALUES(?, ?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(new_id())
        .bind(now_ms())
        .bind(e.host_id)
        .bind(host_name)
        .bind(e.module)
        .bind(e.action)
        .bind(clip(e.target))
        .bind(e.ok)
        .bind(clip(e.detail))
        .execute(self.pool())
        .await?;
        sqlx::query("DELETE FROM audit_log WHERE ts < ?")
            .bind(now_ms() - RETENTION_MS)
            .execute(self.pool())
            .await?;
        sqlx::query(
            "DELETE FROM audit_log WHERE id IN (SELECT id FROM audit_log ORDER BY ts DESC LIMIT -1 OFFSET ?)",
        )
        .bind(MAX_ENTRIES)
        .execute(self.pool())
        .await?;
        Ok(())
    }

    /// Newest first.
    pub async fn audit_list(&self, f: &AuditFilter) -> Result<Vec<AuditEntry>> {
        let text = f.text.as_ref().map(|t| format!("%{t}%"));
        Ok(sqlx::query_as(
            "SELECT id, ts, host_id, host_name, module, action, target, ok, detail FROM audit_log
             WHERE ts >= ?6 AND (?1 IS NULL OR host_id = ?1) AND (?2 IS NULL OR module = ?2) AND (?3 IS NULL OR ok = ?3)
               AND (?4 IS NULL OR action LIKE ?4 OR target LIKE ?4 OR detail LIKE ?4 OR host_name LIKE ?4)
             ORDER BY ts DESC LIMIT ?5",
        )
        .bind(&f.host_id)
        .bind(&f.module)
        .bind(f.ok)
        .bind(text)
        .bind(f.limit.unwrap_or(500).clamp(1, MAX_ENTRIES))
        .bind(now_ms() - RETENTION_MS)
        .fetch_all(self.pool())
        .await?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn records_filters_and_clips() {
        let db = Db::memory().await.unwrap();
        db.audit(AuditInput {
            module: "docker",
            action: "restart",
            target: "web",
            ok: true,
            ..Default::default()
        })
        .await
        .unwrap();
        let long = "x".repeat(5000);
        db.audit(AuditInput {
            module: "editor",
            action: "save",
            target: "/etc/nginx/nginx.conf",
            ok: false,
            detail: &long,
            ..Default::default()
        })
        .await
        .unwrap();
        let all = db.audit_list(&AuditFilter::default()).await.unwrap();
        assert_eq!(all.len(), 2);
        assert_eq!(all[0].action, "save", "newest first");
        assert!(all[0].detail.len() < 2100);
        let failed = db
            .audit_list(&AuditFilter {
                ok: Some(false),
                ..Default::default()
            })
            .await
            .unwrap();
        assert_eq!(failed.len(), 1);
        let docker = db
            .audit_list(&AuditFilter {
                module: Some("docker".into()),
                ..Default::default()
            })
            .await
            .unwrap();
        assert_eq!(docker[0].target, "web");
    }
}
