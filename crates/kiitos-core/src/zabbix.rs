//! Zabbix servers (token in the vault) and links to Kiitos hosts.

use kiitos_vault::UnlockedVault;
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use ts_rs::TS;

use crate::secrets::kind;
use crate::{CoreError, Db, Result, new_id, now_ms};

#[derive(Debug, Clone, Serialize, Deserialize, FromRow, TS)]
#[ts(export)]
pub struct ZabbixServer {
    pub id: String,
    pub name: String,
    pub url: String,
    pub verify_tls: bool,
    pub poll_interval_secs: i64,
    pub min_severity_notify: i64,
    pub api_version: Option<String>,
    #[sqlx(skip)]
    pub has_token: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ZabbixServerInput {
    pub name: String,
    pub url: String,
    /// New API token; `None` keeps the current one.
    pub token: Option<String>,
    pub verify_tls: bool,
    pub poll_interval_secs: i64,
    pub min_severity_notify: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow, TS)]
#[ts(export)]
pub struct ZabbixLink {
    pub host_id: String,
    pub zabbix_server_id: String,
    pub zabbix_hostid: String,
    pub match_kind: String,
}

impl Db {
    pub async fn list_zabbix_servers(&self) -> Result<Vec<ZabbixServer>> {
        let rows: Vec<(String, Option<String>)> =
            sqlx::query_as("SELECT id, token_secret_id FROM zabbix_server")
                .fetch_all(self.pool())
                .await?;
        let mut list = sqlx::query_as::<_, ZabbixServer>(
            "SELECT id, name, url, verify_tls, poll_interval_secs, min_severity_notify, api_version FROM zabbix_server
             ORDER BY name COLLATE NOCASE",
        )
        .fetch_all(self.pool())
        .await?;
        for s in &mut list {
            s.has_token = rows.iter().any(|(id, t)| id == &s.id && t.is_some());
        }
        Ok(list)
    }

    pub async fn get_zabbix_server(&self, id: &str) -> Result<ZabbixServer> {
        self.list_zabbix_servers()
            .await?
            .into_iter()
            .find(|s| s.id == id)
            .ok_or_else(|| CoreError::NotFound(format!("zabbix server {id}")))
    }

    pub async fn zabbix_token(&self, vault: &UnlockedVault, id: &str) -> Result<Option<String>> {
        let row: Option<(Option<String>,)> =
            sqlx::query_as("SELECT token_secret_id FROM zabbix_server WHERE id = ?")
                .bind(id)
                .fetch_optional(self.pool())
                .await?;
        match row.and_then(|(t,)| t) {
            Some(s) => Ok(Some(
                String::from_utf8_lossy(&self.get_secret(vault, &s).await?).into_owned(),
            )),
            None => Ok(None),
        }
    }

    pub async fn save_zabbix_server(
        &self,
        vault: &UnlockedVault,
        id: Option<&str>,
        input: ZabbixServerInput,
        api_version: Option<&str>,
    ) -> Result<ZabbixServer> {
        if input.name.trim().is_empty() || input.url.trim().is_empty() {
            return Err(CoreError::Invalid("name and url are required".into()));
        }
        let sid = id.map(str::to_string).unwrap_or_else(new_id);
        let current: Option<(Option<String>,)> = match id {
            Some(i) => {
                sqlx::query_as("SELECT token_secret_id FROM zabbix_server WHERE id = ?")
                    .bind(i)
                    .fetch_optional(self.pool())
                    .await?
            }
            None => None,
        };
        let mut token = current.and_then(|(t,)| t);
        if let Some(t) = input.token.as_deref().filter(|t| !t.trim().is_empty()) {
            token = Some(
                self.upsert_secret(
                    vault,
                    token.as_deref(),
                    kind::API_TOKEN,
                    t.trim().as_bytes(),
                )
                .await?,
            );
        }
        let now = now_ms();
        sqlx::query(
            "INSERT INTO zabbix_server(id, name, url, token_secret_id, verify_tls, poll_interval_secs, min_severity_notify,
             api_version, created_at, updated_at) VALUES(?,?,?,?,?,?,?,?,?,?)
             ON CONFLICT(id) DO UPDATE SET name=excluded.name, url=excluded.url, token_secret_id=excluded.token_secret_id,
             verify_tls=excluded.verify_tls, poll_interval_secs=excluded.poll_interval_secs,
             min_severity_notify=excluded.min_severity_notify, api_version=COALESCE(excluded.api_version, api_version),
             updated_at=excluded.updated_at",
        )
        .bind(&sid)
        .bind(input.name.trim())
        .bind(input.url.trim())
        .bind(&token)
        .bind(input.verify_tls)
        .bind(input.poll_interval_secs.clamp(10, 3600))
        .bind(input.min_severity_notify.clamp(0, 5))
        .bind(api_version)
        .bind(now)
        .bind(now)
        .execute(self.pool())
        .await?;
        self.get_zabbix_server(&sid).await
    }

    pub async fn delete_zabbix_server(&self, id: &str) -> Result<()> {
        let row: Option<(Option<String>,)> =
            sqlx::query_as("SELECT token_secret_id FROM zabbix_server WHERE id = ?")
                .bind(id)
                .fetch_optional(self.pool())
                .await?;
        sqlx::query("DELETE FROM zabbix_server WHERE id = ?")
            .bind(id)
            .execute(self.pool())
            .await?;
        if let Some(t) = row.and_then(|(t,)| t) {
            self.delete_secret(&t).await?;
        }
        Ok(())
    }

    pub async fn list_zabbix_links(&self) -> Result<Vec<ZabbixLink>> {
        Ok(sqlx::query_as::<_, ZabbixLink>(
            "SELECT host_id, zabbix_server_id, zabbix_hostid, match_kind FROM zabbix_link",
        )
        .fetch_all(self.pool())
        .await?)
    }

    pub async fn set_zabbix_link(
        &self,
        host_id: &str,
        server_id: &str,
        zabbix_hostid: Option<&str>,
        match_kind: &str,
    ) -> Result<()> {
        match zabbix_hostid {
            Some(z) => {
                sqlx::query(
                    "INSERT INTO zabbix_link(host_id, zabbix_server_id, zabbix_hostid, match_kind) VALUES(?,?,?,?)
                     ON CONFLICT(host_id, zabbix_server_id) DO UPDATE SET zabbix_hostid=excluded.zabbix_hostid,
                     match_kind=excluded.match_kind",
                )
                .bind(host_id)
                .bind(server_id)
                .bind(z)
                .bind(match_kind)
                .execute(self.pool())
                .await?;
            }
            None => {
                sqlx::query("DELETE FROM zabbix_link WHERE host_id = ? AND zabbix_server_id = ?")
                    .bind(host_id)
                    .bind(server_id)
                    .execute(self.pool())
                    .await?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hosts::HostInput;
    use kiitos_vault::KdfParams;

    #[tokio::test]
    async fn servers_tokens_and_links() {
        let db = Db::memory().await.unwrap();
        let v = db
            .create_vault(b"pw", KdfParams::insecure_for_tests())
            .await
            .unwrap();
        let input = ZabbixServerInput {
            name: "Zabbix A".into(),
            url: "https://zabbix-a.example.com".into(),
            token: Some("tok".into()),
            verify_tls: true,
            poll_interval_secs: 5,
            min_severity_notify: 3,
        };
        let s = db
            .save_zabbix_server(&v, None, input.clone(), Some("7.0.32"))
            .await
            .unwrap();
        assert!(s.has_token);
        assert_eq!(s.poll_interval_secs, 10);
        assert_eq!(
            db.zabbix_token(&v, &s.id).await.unwrap().as_deref(),
            Some("tok")
        );
        let s2 = db
            .save_zabbix_server(
                &v,
                Some(&s.id),
                ZabbixServerInput {
                    token: None,
                    ..input
                },
                None,
            )
            .await
            .unwrap();
        assert_eq!(s2.api_version.as_deref(), Some("7.0.32"));
        assert_eq!(
            db.zabbix_token(&v, &s.id).await.unwrap().as_deref(),
            Some("tok")
        );
        let h = db
            .save_host(
                &v,
                None,
                HostInput {
                    name: "web-01".into(),
                    address: "10.0.1.10".into(),
                    ..Default::default()
                },
            )
            .await
            .unwrap();
        db.set_zabbix_link(&h.id, &s.id, Some("10084"), "auto")
            .await
            .unwrap();
        assert_eq!(db.list_zabbix_links().await.unwrap().len(), 1);
        db.set_zabbix_link(&h.id, &s.id, None, "manual")
            .await
            .unwrap();
        assert!(db.list_zabbix_links().await.unwrap().is_empty());
        db.delete_zabbix_server(&s.id).await.unwrap();
        assert!(db.list_zabbix_servers().await.unwrap().is_empty());
    }
}
