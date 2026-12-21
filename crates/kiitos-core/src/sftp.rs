//! SFTP bookmarks and transfer history.

use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use ts_rs::TS;

use crate::{Db, Result, new_id};

#[derive(Debug, Clone, Serialize, Deserialize, FromRow, TS)]
#[ts(export)]
pub struct Bookmark {
    pub id: String,
    /// `None` = local computer.
    pub host_id: Option<String>,
    pub path: String,
    pub name: String,
}

#[derive(Debug, Clone, Serialize, FromRow, TS)]
#[ts(export)]
pub struct TransferLog {
    pub id: String,
    pub source: String,
    pub destination: String,
    pub bytes: i64,
    pub status: String,
    pub error: Option<String>,
    pub started_at: i64,
    pub finished_at: Option<i64>,
}

impl Db {
    pub async fn list_bookmarks(&self, host_id: Option<&str>) -> Result<Vec<Bookmark>> {
        Ok(sqlx::query_as::<_, Bookmark>(
            "SELECT id, host_id, path, name FROM sftp_bookmark WHERE host_id IS ? ORDER BY name COLLATE NOCASE",
        )
        .bind(host_id)
        .fetch_all(self.pool())
        .await?)
    }

    pub async fn add_bookmark(
        &self,
        host_id: Option<&str>,
        path: &str,
        name: &str,
    ) -> Result<Bookmark> {
        let id = new_id();
        sqlx::query("INSERT INTO sftp_bookmark(id, host_id, path, name) VALUES(?,?,?,?)")
            .bind(&id)
            .bind(host_id)
            .bind(path)
            .bind(name)
            .execute(self.pool())
            .await?;
        Ok(Bookmark {
            id,
            host_id: host_id.map(str::to_string),
            path: path.into(),
            name: name.into(),
        })
    }

    pub async fn delete_bookmark(&self, id: &str) -> Result<()> {
        sqlx::query("DELETE FROM sftp_bookmark WHERE id = ?")
            .bind(id)
            .execute(self.pool())
            .await?;
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn log_transfer(
        &self,
        id: &str,
        source: &str,
        destination: &str,
        bytes: i64,
        status: &str,
        error: Option<&str>,
        started_at: i64,
        finished_at: i64,
    ) -> Result<()> {
        sqlx::query(
            "INSERT OR REPLACE INTO transfer_log(id, source, destination, bytes, status, error, started_at, finished_at)
             VALUES(?,?,?,?,?,?,?,?)",
        )
        .bind(id)
        .bind(source)
        .bind(destination)
        .bind(bytes)
        .bind(status)
        .bind(error)
        .bind(started_at)
        .bind(finished_at)
        .execute(self.pool())
        .await?;
        sqlx::query("DELETE FROM transfer_log WHERE id NOT IN (SELECT id FROM transfer_log ORDER BY started_at DESC LIMIT 500)")
            .execute(self.pool())
            .await?;
        Ok(())
    }

    pub async fn list_transfers(&self, limit: i64) -> Result<Vec<TransferLog>> {
        Ok(sqlx::query_as::<_, TransferLog>(
            "SELECT id, source, destination, bytes, status, error, started_at, finished_at FROM transfer_log
             ORDER BY started_at DESC LIMIT ?",
        )
        .bind(limit)
        .fetch_all(self.pool())
        .await?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn bookmarks_and_history() {
        let db = Db::memory().await.unwrap();
        let b = db.add_bookmark(None, "/home/demo", "Inicio").await.unwrap();
        assert_eq!(db.list_bookmarks(None).await.unwrap().len(), 1);
        db.delete_bookmark(&b.id).await.unwrap();
        assert!(db.list_bookmarks(None).await.unwrap().is_empty());
        db.log_transfer("t1", "local:/a", "web:/b", 10, "done", None, 1, 2)
            .await
            .unwrap();
        assert_eq!(db.list_transfers(10).await.unwrap()[0].bytes, 10);
    }
}
