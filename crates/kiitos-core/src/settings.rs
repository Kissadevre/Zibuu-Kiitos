use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::{Db, Result};

impl Db {
    /// Reads a JSON setting.
    pub async fn setting<T: DeserializeOwned>(&self, key: &str) -> Result<Option<T>> {
        let row: Option<(String,)> = sqlx::query_as("SELECT value FROM setting WHERE key = ?")
            .bind(key)
            .fetch_optional(self.pool())
            .await?;
        row.map(|(v,)| serde_json::from_str(&v).map_err(Into::into))
            .transpose()
    }

    /// Writes a JSON setting.
    pub async fn set_setting<T: Serialize>(&self, key: &str, value: &T) -> Result<()> {
        let json = serde_json::to_string(value)?;
        sqlx::query(
            "INSERT INTO setting(key, value) VALUES(?, ?)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        )
        .bind(key)
        .bind(json)
        .execute(self.pool())
        .await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use crate::Db;

    #[tokio::test]
    async fn settings_roundtrip() {
        let db = Db::memory().await.unwrap();
        assert_eq!(db.setting::<u32>("x").await.unwrap(), None);
        db.set_setting("x", &5u32).await.unwrap();
        db.set_setting("x", &7u32).await.unwrap();
        assert_eq!(db.setting::<u32>("x").await.unwrap(), Some(7));
    }
}
