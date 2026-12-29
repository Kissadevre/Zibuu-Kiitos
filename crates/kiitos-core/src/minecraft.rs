//! Minecraft servers for the RCON console (docs/modulos/minecraft.md).

use kiitos_vault::UnlockedVault;
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use ts_rs::TS;

use crate::{CoreError, Db, Result, new_id, now_ms, secrets::kind};

/// History entries kept per server.
pub const HISTORY_LIMIT: i64 = 500;

#[derive(Debug, Clone, Serialize, FromRow, TS)]
#[ts(export)]
pub struct MinecraftServer {
    pub id: String,
    pub name: String,
    pub host_id: Option<String>,
    /// `ssh` (tunnel through the host) or `direct`.
    pub mode: String,
    pub rcon_host: String,
    pub rcon_port: i64,
    #[serde(skip)]
    #[ts(skip)]
    pub password_secret_id: Option<String>,
    pub server_dir: String,
    /// Empty: `<server_dir>/logs/latest.log`.
    pub log_path: String,
    pub log_sudo: bool,
    pub created_at: i64,
    pub updated_at: i64,
}

impl MinecraftServer {
    pub fn has_password(&self) -> bool {
        self.password_secret_id.is_some()
    }

    /// The log file the console follows.
    pub fn log_file(&self) -> Option<String> {
        if !self.log_path.is_empty() {
            Some(self.log_path.clone())
        } else if !self.server_dir.is_empty() {
            Some(format!(
                "{}/logs/latest.log",
                self.server_dir.trim_end_matches('/')
            ))
        } else {
            None
        }
    }
}

#[derive(Debug, Clone, Deserialize, TS)]
#[ts(export)]
pub struct MinecraftServerInput {
    pub name: String,
    pub host_id: Option<String>,
    pub mode: String,
    pub rcon_host: String,
    pub rcon_port: i64,
    /// New RCON password; `None` keeps the current one.
    pub password: Option<String>,
    pub server_dir: String,
    pub log_path: String,
    pub log_sudo: bool,
}

impl MinecraftServerInput {
    /// Checks everything that does not need the database.
    pub fn validate(&self) -> Result<()> {
        if self.name.trim().is_empty() {
            return Err(CoreError::Invalid("name is required".into()));
        }
        if !matches!(self.mode.as_str(), "ssh" | "direct") {
            return Err(CoreError::Invalid("mode must be ssh or direct".into()));
        }
        if self.mode == "ssh" && self.host_id.is_none() {
            return Err(CoreError::Invalid("an SSH tunnel needs a host".into()));
        }
        if !(1..=65535).contains(&self.rcon_port) || self.rcon_host.trim().is_empty() {
            return Err(CoreError::Invalid("invalid RCON address".into()));
        }
        for p in [&self.server_dir, &self.log_path] {
            if !p.is_empty() && (!p.starts_with('/') || p.contains('\0')) {
                return Err(CoreError::Invalid("paths must be absolute".into()));
            }
        }
        Ok(())
    }
}

/// Commands whose text may carry credentials: never kept in the history.
pub fn looks_sensitive(command: &str) -> bool {
    let c = command.to_lowercase();
    [
        "password", "pass", "token", "secret", "key", "login", "register", "auth",
    ]
    .iter()
    .any(|w| c.contains(w))
}

const COLUMNS: &str = "id, name, host_id, mode, rcon_host, rcon_port, password_secret_id, server_dir, log_path, log_sudo, created_at, updated_at";

impl Db {
    pub async fn minecraft_servers(&self) -> Result<Vec<MinecraftServer>> {
        Ok(sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "SELECT {COLUMNS} FROM minecraft_server ORDER BY name COLLATE NOCASE"
        )))
        .fetch_all(self.pool())
        .await?)
    }

    pub async fn minecraft_server(&self, id: &str) -> Result<MinecraftServer> {
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "SELECT {COLUMNS} FROM minecraft_server WHERE id = ?"
        )))
        .bind(id)
        .fetch_optional(self.pool())
        .await?
        .ok_or_else(|| CoreError::NotFound(format!("minecraft server {id}")))
    }

    pub async fn save_minecraft_server(
        &self,
        vault: &UnlockedVault,
        id: Option<&str>,
        input: MinecraftServerInput,
    ) -> Result<MinecraftServer> {
        input.validate()?;
        let name = input.name.trim();
        let existing = match id {
            Some(id) => Some(self.minecraft_server(id).await?),
            None => None,
        };
        let current = existing.as_ref().and_then(|e| e.password_secret_id.clone());
        // A new password is stored as a new secret and only replaces the old
        // one once the row is saved: a failed save changes nothing.
        let staged = match &input.password {
            Some(pw) => Some(
                self.put_secret(vault, kind::PASSWORD, pw.as_bytes())
                    .await?,
            ),
            None => None,
        };
        let secret = staged.clone().or(current.clone());
        let now = now_ms();
        let saved: Result<String> = async {
            let id = match existing {
                Some(e) => {
                    // Settings and password in one transaction. A save without
                    // a password never touches it; with one, the secret it
                    // replaces is read and deleted inside the same transaction,
                    // so overlapping saves cannot orphan or mix anything.
                    let mut tx = self.pool().begin().await?;
                    sqlx::query(
                        "UPDATE minecraft_server SET name=?, host_id=?, mode=?, rcon_host=?, rcon_port=?,
                         server_dir=?, log_path=?, log_sudo=?, updated_at=? WHERE id=?",
                    )
                    .bind(name)
                    .bind(&input.host_id)
                    .bind(&input.mode)
                    .bind(input.rcon_host.trim())
                    .bind(input.rcon_port)
                    .bind(input.server_dir.trim())
                    .bind(input.log_path.trim())
                    .bind(input.log_sudo)
                    .bind(now)
                    .bind(&e.id)
                    .execute(&mut *tx)
                    .await?;
                    if let Some(new) = &staged {
                        let (old,): (Option<String>,) = sqlx::query_as(
                            "SELECT password_secret_id FROM minecraft_server WHERE id = ?",
                        )
                        .bind(&e.id)
                        .fetch_one(&mut *tx)
                        .await?;
                        sqlx::query("UPDATE minecraft_server SET password_secret_id = ? WHERE id = ?")
                            .bind(new)
                            .bind(&e.id)
                            .execute(&mut *tx)
                            .await?;
                        if let Some(old) = old.filter(|o| o != new) {
                            sqlx::query("DELETE FROM secret WHERE id = ?")
                                .bind(old)
                                .execute(&mut *tx)
                                .await?;
                        }
                    }
                    tx.commit().await?;
                    e.id
                }
                None => {
                    let id = new_id();
                    sqlx::query(
                        "INSERT INTO minecraft_server(id, name, host_id, mode, rcon_host, rcon_port, password_secret_id,
                         server_dir, log_path, log_sudo, created_at, updated_at) VALUES(?,?,?,?,?,?,?,?,?,?,?,?)",
                    )
                    .bind(&id)
                    .bind(name)
                    .bind(&input.host_id)
                    .bind(&input.mode)
                    .bind(input.rcon_host.trim())
                    .bind(input.rcon_port)
                    .bind(&secret)
                    .bind(input.server_dir.trim())
                    .bind(input.log_path.trim())
                    .bind(input.log_sudo)
                    .bind(now)
                    .bind(now)
                    .execute(self.pool())
                    .await?;
                    id
                }
            };
            Ok(id)
        }
        .await;
        let id = match saved {
            Ok(id) => id,
            Err(e) => {
                if let Some(new) = &staged {
                    let _ = self.delete_secret(new).await;
                }
                return Err(e);
            }
        };
        self.minecraft_server(&id).await
    }

    pub async fn delete_minecraft_server(&self, id: &str) -> Result<()> {
        self.minecraft_server(id).await?;
        // The password read is the one of the row deleted (one transaction).
        let mut tx = self.pool().begin().await?;
        let (secret,): (Option<String>,) =
            sqlx::query_as("SELECT password_secret_id FROM minecraft_server WHERE id = ?")
                .bind(id)
                .fetch_one(&mut *tx)
                .await?;
        sqlx::query("DELETE FROM minecraft_server WHERE id = ?")
            .bind(id)
            .execute(&mut *tx)
            .await?;
        if let Some(sid) = secret {
            sqlx::query("DELETE FROM secret WHERE id = ?")
                .bind(sid)
                .execute(&mut *tx)
                .await?;
        }
        tx.commit().await?;
        Ok(())
    }

    /// Remembers a command (unless it looks like it carries credentials).
    pub async fn minecraft_history_add(&self, server_id: &str, command: &str) -> Result<()> {
        let command = command.trim();
        if command.is_empty() || looks_sensitive(command) {
            return Ok(());
        }
        sqlx::query("INSERT INTO minecraft_history(id, server_id, command, ts) VALUES(?, ?, ?, ?)")
            .bind(new_id())
            .bind(server_id)
            .bind(command)
            .bind(now_ms())
            .execute(self.pool())
            .await?;
        sqlx::query(
            "DELETE FROM minecraft_history WHERE server_id = ?1 AND id NOT IN
             (SELECT id FROM minecraft_history WHERE server_id = ?1 ORDER BY ts DESC, id DESC LIMIT ?2)",
        )
        .bind(server_id)
        .bind(HISTORY_LIMIT)
        .execute(self.pool())
        .await?;
        Ok(())
    }

    /// Oldest first (newest at the end, like a shell).
    pub async fn minecraft_history(&self, server_id: &str) -> Result<Vec<String>> {
        let rows: Vec<(String,)> = sqlx::query_as(
            "SELECT command FROM minecraft_history WHERE server_id = ? ORDER BY ts, id",
        )
        .bind(server_id)
        .fetch_all(self.pool())
        .await?;
        Ok(rows.into_iter().map(|(c,)| c).collect())
    }

    pub async fn minecraft_history_clear(&self, server_id: &str) -> Result<()> {
        sqlx::query("DELETE FROM minecraft_history WHERE server_id = ?")
            .bind(server_id)
            .execute(self.pool())
            .await?;
        Ok(())
    }

    pub async fn minecraft_completions(&self, server_id: &str) -> Result<Vec<String>> {
        let (json,): (String,) =
            sqlx::query_as("SELECT completions FROM minecraft_server WHERE id = ?")
                .bind(server_id)
                .fetch_one(self.pool())
                .await?;
        Ok(serde_json::from_str(&json).unwrap_or_default())
    }

    pub async fn set_minecraft_completions(
        &self,
        server_id: &str,
        commands: &[String],
    ) -> Result<()> {
        sqlx::query("UPDATE minecraft_server SET completions = ? WHERE id = ?")
            .bind(serde_json::to_string(commands)?)
            .bind(server_id)
            .execute(self.pool())
            .await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use kiitos_vault::KdfParams;

    #[tokio::test]
    async fn servers_history_and_secrets() {
        let db = Db::memory().await.unwrap();
        let v = db
            .create_vault(b"pw", KdfParams::insecure_for_tests())
            .await
            .unwrap();
        sqlx::query("INSERT INTO host(id, name, address, created_at, updated_at) VALUES('h1', 'paimon', 'paimon', 0, 0)")
            .execute(db.pool())
            .await
            .unwrap();
        let input = |pw: Option<&str>| MinecraftServerInput {
            name: "Pruebas".into(),
            host_id: Some("h1".into()),
            mode: "ssh".into(),
            rcon_host: "127.0.0.1".into(),
            rcon_port: 25575,
            password: pw.map(str::to_string),
            server_dir: "/srv/paper/".into(),
            log_path: String::new(),
            log_sudo: false,
        };
        let s = db
            .save_minecraft_server(&v, None, input(Some("rcon-1")))
            .await
            .unwrap();
        assert!(s.has_password());
        assert_eq!(s.log_file().as_deref(), Some("/srv/paper/logs/latest.log"));
        let sid = s.password_secret_id.clone().unwrap();
        // Saving without a password keeps it.
        let s = db
            .save_minecraft_server(&v, Some(&s.id), input(None))
            .await
            .unwrap();
        assert_eq!(s.password_secret_id.as_deref(), Some(sid.as_str()));
        assert_eq!(db.get_secret(&v, &sid).await.unwrap().as_slice(), b"rcon-1");

        db.minecraft_history_add(&s.id, "list").await.unwrap();
        db.minecraft_history_add(&s.id, "authme register hunter2")
            .await
            .unwrap();
        db.minecraft_history_add(&s.id, "say hola").await.unwrap();
        assert_eq!(
            db.minecraft_history(&s.id).await.unwrap(),
            ["list", "say hola"]
        );

        db.set_minecraft_completions(&s.id, &["tps".into(), "spark".into()])
            .await
            .unwrap();
        assert_eq!(
            db.minecraft_completions(&s.id).await.unwrap(),
            ["tps", "spark"]
        );

        let mut bad = input(None);
        bad.host_id = None;
        assert!(
            db.save_minecraft_server(&v, None, bad).await.is_err(),
            "ssh needs a host"
        );

        // A failed update (unknown host) keeps the stored password.
        let mut broken = input(Some("rcon-2"));
        broken.host_id = Some("missing".into());
        assert!(
            db.save_minecraft_server(&v, Some(&s.id), broken)
                .await
                .is_err()
        );
        let kept = db.minecraft_server(&s.id).await.unwrap();
        assert_eq!(kept.password_secret_id.as_deref(), Some(sid.as_str()));
        assert_eq!(db.get_secret(&v, &sid).await.unwrap().as_slice(), b"rcon-1");

        db.delete_minecraft_server(&s.id).await.unwrap();
        assert!(
            db.get_secret(&v, &sid).await.is_err(),
            "its password goes too"
        );

        // Deleting the host removes its servers and their passwords.
        let s2 = db
            .save_minecraft_server(&v, None, input(Some("rcon-3")))
            .await
            .unwrap();
        let sid2 = s2.password_secret_id.clone().unwrap();
        db.delete_host("h1").await.unwrap();
        assert!(db.minecraft_servers().await.unwrap().is_empty());
        assert!(db.get_secret(&v, &sid2).await.is_err());
    }

    #[tokio::test]
    async fn deleting_a_group_with_its_hosts_removes_their_secrets() {
        let db = Db::memory().await.unwrap();
        let v = db
            .create_vault(b"pw", KdfParams::insecure_for_tests())
            .await
            .unwrap();
        let ssh = db.put_secret(&v, kind::PASSWORD, b"ssh-pw").await.unwrap();
        sqlx::query("INSERT INTO host_group(id, name, sort, created_at, updated_at) VALUES('g1', 'prod', 0, 0, 0)")
            .execute(db.pool())
            .await
            .unwrap();
        sqlx::query(
            "INSERT INTO host(id, name, address, group_id, password_secret_id, created_at, updated_at)
             VALUES('h1', 'paimon', 'paimon', 'g1', ?, 0, 0)",
        )
        .bind(&ssh)
        .execute(db.pool())
        .await
        .unwrap();
        db.set_host_sudo_password(&v, "h1", Some(b"sudo-pw"))
            .await
            .unwrap();
        let sudo = db.host_sudo_secret("h1").await.unwrap().unwrap();
        let mc = db
            .save_minecraft_server(
                &v,
                None,
                MinecraftServerInput {
                    name: "Pruebas".into(),
                    host_id: Some("h1".into()),
                    mode: "ssh".into(),
                    rcon_host: "127.0.0.1".into(),
                    rcon_port: 25575,
                    password: Some("rcon-pw".into()),
                    server_dir: String::new(),
                    log_path: String::new(),
                    log_sudo: false,
                },
            )
            .await
            .unwrap();
        let rcon = mc.password_secret_id.clone().unwrap();
        db.delete_group("g1", crate::hosts::GroupDeleteMode::DeleteHosts)
            .await
            .unwrap();
        for sid in [ssh, sudo, rcon] {
            assert!(
                db.get_secret(&v, &sid).await.is_err(),
                "secret {sid} left behind"
            );
        }
    }
}
