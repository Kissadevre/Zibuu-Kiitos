//! Log files saved per host (Sistema → Logs).

use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use ts_rs::TS;

use crate::{CoreError, Db, Result, new_id, now_ms};

#[derive(Debug, Clone, Serialize, FromRow, TS)]
#[ts(export)]
pub struct LogFavorite {
    pub id: String,
    pub host_id: String,
    pub label: String,
    pub path: String,
    pub sudo: bool,
    pub created_at: i64,
}

#[derive(Debug, Clone, Deserialize, TS)]
#[ts(export)]
pub struct LogFavoriteInput {
    pub label: String,
    pub path: String,
    pub sudo: bool,
}

impl Db {
    pub async fn log_favorites(&self, host_id: &str) -> Result<Vec<LogFavorite>> {
        Ok(sqlx::query_as(
            "SELECT id, host_id, label, path, sudo, created_at FROM log_favorite
             WHERE host_id = ? ORDER BY label COLLATE NOCASE, path",
        )
        .bind(host_id)
        .fetch_all(self.pool())
        .await?)
    }

    /// Adds (or updates the label and sudo of) a saved log file.
    pub async fn save_log_favorite(
        &self,
        host_id: &str,
        input: LogFavoriteInput,
    ) -> Result<LogFavorite> {
        let path = input.path.trim();
        if path.is_empty() || !path.starts_with('/') || path.contains('\0') || path.len() > 4096 {
            return Err(CoreError::Invalid("log path must be absolute".into()));
        }
        sqlx::query(
            "INSERT INTO log_favorite(id, host_id, label, path, sudo, created_at) VALUES(?, ?, ?, ?, ?, ?)
             ON CONFLICT(host_id, path) DO UPDATE SET label = excluded.label, sudo = excluded.sudo",
        )
        .bind(new_id())
        .bind(host_id)
        .bind(input.label.trim())
        .bind(path)
        .bind(input.sudo)
        .bind(now_ms())
        .execute(self.pool())
        .await?;
        let row: LogFavorite = sqlx::query_as(
            "SELECT id, host_id, label, path, sudo, created_at FROM log_favorite WHERE host_id = ? AND path = ?",
        )
        .bind(host_id)
        .bind(path)
        .fetch_one(self.pool())
        .await?;
        Ok(row)
    }

    pub async fn delete_log_favorite(&self, id: &str) -> Result<()> {
        sqlx::query("DELETE FROM log_favorite WHERE id = ?")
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
    async fn favorites_are_per_host_and_unique_by_path() {
        let db = Db::memory().await.unwrap();
        sqlx::query("INSERT INTO host(id, name, address, created_at, updated_at) VALUES('h1', 'web', 'web', 0, 0)")
            .execute(db.pool())
            .await
            .unwrap();
        let input = |label: &str, sudo| LogFavoriteInput {
            label: label.into(),
            path: "/var/log/nginx/error.log".into(),
            sudo,
        };
        db.save_log_favorite("h1", input("nginx", false))
            .await
            .unwrap();
        let again = db
            .save_log_favorite("h1", input("errores", true))
            .await
            .unwrap();
        assert!(again.sudo && again.label == "errores");
        assert_eq!(db.log_favorites("h1").await.unwrap().len(), 1);
        assert!(
            db.save_log_favorite(
                "h1",
                LogFavoriteInput {
                    label: String::new(),
                    path: "relative.log".into(),
                    sudo: false
                }
            )
            .await
            .is_err()
        );
        db.delete_log_favorite(&again.id).await.unwrap();
        assert!(db.log_favorites("h1").await.unwrap().is_empty());
    }
}
