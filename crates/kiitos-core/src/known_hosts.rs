//! Trusted SSH host keys (trust on first use, block on change).

use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use ts_rs::TS;

use crate::{Db, Result, new_id, now_ms};

#[derive(Debug, Clone, Serialize, Deserialize, FromRow, TS)]
#[ts(export)]
pub struct KnownHost {
    pub id: String,
    pub host_pattern: String,
    pub key_type: String,
    pub fingerprint_sha256: String,
    pub public_key: String,
    pub first_seen: i64,
    pub last_seen: i64,
}

/// Result of checking a presented host key.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "status", rename_all = "snake_case")]
#[ts(export)]
pub enum HostKeyStatus {
    Trusted,
    Unknown,
    /// A different key of the same type was trusted before.
    Changed {
        previous_fingerprint: String,
    },
}

/// `host:port` as stored.
pub fn pattern(host: &str, port: u16) -> String {
    format!("{}:{port}", host.to_lowercase())
}

impl Db {
    pub async fn check_host_key(
        &self,
        host: &str,
        port: u16,
        key_type: &str,
        fingerprint: &str,
    ) -> Result<HostKeyStatus> {
        let rows: Vec<(String, String)> = sqlx::query_as(
            "SELECT key_type, fingerprint_sha256 FROM known_host WHERE host_pattern = ?",
        )
        .bind(pattern(host, port))
        .fetch_all(self.pool())
        .await?;
        if rows.iter().any(|(_, f)| f == fingerprint) {
            sqlx::query("UPDATE known_host SET last_seen = ? WHERE host_pattern = ? AND fingerprint_sha256 = ?")
                .bind(now_ms())
                .bind(pattern(host, port))
                .bind(fingerprint)
                .execute(self.pool())
                .await?;
            return Ok(HostKeyStatus::Trusted);
        }
        if let Some((_, f)) = rows.iter().find(|(t, _)| t == key_type) {
            return Ok(HostKeyStatus::Changed {
                previous_fingerprint: f.clone(),
            });
        }
        if let Some((_, f)) = rows.first() {
            // Different algorithm than the trusted one: treat as change too.
            return Ok(HostKeyStatus::Changed {
                previous_fingerprint: f.clone(),
            });
        }
        Ok(HostKeyStatus::Unknown)
    }

    /// Trusts a key, replacing any key of the same type for that host.
    pub async fn trust_host_key(
        &self,
        host: &str,
        port: u16,
        key_type: &str,
        fingerprint: &str,
        public_key: &str,
    ) -> Result<()> {
        let p = pattern(host, port);
        let now = now_ms();
        sqlx::query("DELETE FROM known_host WHERE host_pattern = ?")
            .bind(&p)
            .execute(self.pool())
            .await?;
        sqlx::query(
            "INSERT INTO known_host(id, host_pattern, key_type, fingerprint_sha256, public_key, first_seen, last_seen)
             VALUES(?,?,?,?,?,?,?)",
        )
        .bind(new_id())
        .bind(&p)
        .bind(key_type)
        .bind(fingerprint)
        .bind(public_key)
        .bind(now)
        .bind(now)
        .execute(self.pool())
        .await?;
        Ok(())
    }

    /// Adds a key without removing others (used by known_hosts import).
    pub async fn add_known_host(
        &self,
        p: &str,
        key_type: &str,
        fingerprint: &str,
        public_key: &str,
    ) -> Result<bool> {
        let now = now_ms();
        let res = sqlx::query(
            "INSERT INTO known_host(id, host_pattern, key_type, fingerprint_sha256, public_key, first_seen, last_seen)
             VALUES(?,?,?,?,?,?,?) ON CONFLICT(host_pattern, key_type) DO NOTHING",
        )
        .bind(new_id())
        .bind(p.to_lowercase())
        .bind(key_type)
        .bind(fingerprint)
        .bind(public_key)
        .bind(now)
        .bind(now)
        .execute(self.pool())
        .await?;
        Ok(res.rows_affected() > 0)
    }

    pub async fn list_known_hosts(&self) -> Result<Vec<KnownHost>> {
        Ok(sqlx::query_as::<_, KnownHost>(
            "SELECT id, host_pattern, key_type, fingerprint_sha256, public_key, first_seen, last_seen
             FROM known_host ORDER BY host_pattern",
        )
        .fetch_all(self.pool())
        .await?)
    }

    pub async fn delete_known_host(&self, id: &str) -> Result<()> {
        sqlx::query("DELETE FROM known_host WHERE id = ?")
            .bind(id)
            .execute(self.pool())
            .await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn tofu_then_change_detection() {
        let db = Db::memory().await.unwrap();
        assert_eq!(
            db.check_host_key("H", 22, "ssh-ed25519", "f1")
                .await
                .unwrap(),
            HostKeyStatus::Unknown
        );
        db.trust_host_key("H", 22, "ssh-ed25519", "f1", "pk")
            .await
            .unwrap();
        assert_eq!(
            db.check_host_key("h", 22, "ssh-ed25519", "f1")
                .await
                .unwrap(),
            HostKeyStatus::Trusted
        );
        assert_eq!(
            db.check_host_key("h", 22, "ssh-ed25519", "f2")
                .await
                .unwrap(),
            HostKeyStatus::Changed {
                previous_fingerprint: "f1".into()
            }
        );
        assert_eq!(
            db.check_host_key("h", 2222, "ssh-ed25519", "f2")
                .await
                .unwrap(),
            HostKeyStatus::Unknown
        );
        db.trust_host_key("h", 22, "ssh-ed25519", "f2", "pk2")
            .await
            .unwrap();
        assert_eq!(db.list_known_hosts().await.unwrap().len(), 1);
    }
}
