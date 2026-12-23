//! Hosts, groups, tags, identities and port forwards.

use std::collections::{BTreeMap, HashSet};

use kiitos_vault::UnlockedVault;
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use ts_rs::TS;

use crate::secrets::kind;
use crate::{CoreError, Db, Result, new_id, now_ms};

pub const DEFAULT_PORT: u16 = 22;

/// How a host authenticates.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum AuthMethod {
    Password,
    Key,
    Agent,
    Identity,
    Ask,
}

impl AuthMethod {
    pub fn as_str(self) -> &'static str {
        match self {
            AuthMethod::Password => "password",
            AuthMethod::Key => "key",
            AuthMethod::Agent => "agent",
            AuthMethod::Identity => "identity",
            AuthMethod::Ask => "ask",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "password" => AuthMethod::Password,
            "key" => AuthMethod::Key,
            "agent" => AuthMethod::Agent,
            "identity" => AuthMethod::Identity,
            "ask" => AuthMethod::Ask,
            _ => return None,
        })
    }
}

// ---------------------------------------------------------------- groups

#[derive(Debug, Clone, Serialize, Deserialize, FromRow, TS)]
#[ts(export)]
pub struct Group {
    pub id: String,
    pub parent_id: Option<String>,
    pub name: String,
    pub color: Option<String>,
    pub sort: i64,
    pub default_port: Option<i64>,
    pub default_username: Option<String>,
    pub default_identity_id: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct GroupInput {
    pub parent_id: Option<String>,
    pub name: String,
    pub color: Option<String>,
    pub sort: Option<i64>,
    pub default_port: Option<i64>,
    pub default_username: Option<String>,
    pub default_identity_id: Option<String>,
}

/// What to do with hosts of a deleted group.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum GroupDeleteMode {
    MoveToParent,
    DeleteHosts,
}

// ---------------------------------------------------------------- identities

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Identity {
    pub id: String,
    pub name: String,
    pub username: String,
    pub auth_method: AuthMethod,
    pub key_id: Option<String>,
    pub has_password: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct IdentityInput {
    pub name: String,
    pub username: String,
    pub auth_method: Option<AuthMethod>,
    pub key_id: Option<String>,
    /// New password; `None` keeps the current one.
    pub password: Option<String>,
    #[serde(default)]
    pub clear_password: bool,
}

#[derive(FromRow)]
struct IdentityRow {
    id: String,
    name: String,
    username: String,
    auth_method: String,
    key_id: Option<String>,
    password_secret_id: Option<String>,
}

impl From<IdentityRow> for Identity {
    fn from(r: IdentityRow) -> Self {
        Identity {
            id: r.id,
            name: r.name,
            username: r.username,
            auth_method: AuthMethod::parse(&r.auth_method).unwrap_or(AuthMethod::Ask),
            key_id: r.key_id,
            has_password: r.password_secret_id.is_some(),
        }
    }
}

// ---------------------------------------------------------------- hosts

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Host {
    pub id: String,
    pub group_id: Option<String>,
    pub name: String,
    pub address: String,
    pub port: Option<i64>,
    pub username: Option<String>,
    pub auth_method: Option<AuthMethod>,
    pub identity_id: Option<String>,
    pub key_id: Option<String>,
    pub has_password: bool,
    pub jump_host_id: Option<String>,
    pub agent_forwarding: bool,
    pub keepalive_secs: Option<i64>,
    pub env: BTreeMap<String, String>,
    pub startup_command: Option<String>,
    pub terminal_profile_id: Option<String>,
    pub color: Option<String>,
    pub notes: String,
    pub favorite: bool,
    pub os_hint: Option<String>,
    pub tags: Vec<String>,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct HostInput {
    pub group_id: Option<String>,
    pub name: String,
    pub address: String,
    pub port: Option<i64>,
    pub username: Option<String>,
    pub auth_method: Option<AuthMethod>,
    pub identity_id: Option<String>,
    pub key_id: Option<String>,
    /// New password; `None` keeps the current one.
    pub password: Option<String>,
    #[serde(default)]
    pub clear_password: bool,
    pub jump_host_id: Option<String>,
    #[serde(default)]
    pub agent_forwarding: bool,
    pub keepalive_secs: Option<i64>,
    #[serde(default)]
    pub env: BTreeMap<String, String>,
    pub startup_command: Option<String>,
    pub terminal_profile_id: Option<String>,
    pub color: Option<String>,
    #[serde(default)]
    pub notes: String,
    #[serde(default)]
    pub favorite: bool,
    pub os_hint: Option<String>,
    #[serde(default)]
    pub tags: Vec<String>,
}

#[derive(FromRow)]
struct HostRow {
    id: String,
    group_id: Option<String>,
    name: String,
    address: String,
    port: Option<i64>,
    username: Option<String>,
    auth_method: Option<String>,
    identity_id: Option<String>,
    key_id: Option<String>,
    password_secret_id: Option<String>,
    jump_host_id: Option<String>,
    agent_forwarding: bool,
    keepalive_secs: Option<i64>,
    env: String,
    startup_command: Option<String>,
    terminal_profile_id: Option<String>,
    color: Option<String>,
    notes: String,
    favorite: bool,
    os_hint: Option<String>,
    created_at: i64,
    updated_at: i64,
}

impl HostRow {
    fn into_host(self, tags: Vec<String>) -> Host {
        Host {
            id: self.id,
            group_id: self.group_id,
            name: self.name,
            address: self.address,
            port: self.port,
            username: self.username,
            auth_method: self.auth_method.as_deref().and_then(AuthMethod::parse),
            identity_id: self.identity_id,
            key_id: self.key_id,
            has_password: self.password_secret_id.is_some(),
            jump_host_id: self.jump_host_id,
            agent_forwarding: self.agent_forwarding,
            keepalive_secs: self.keepalive_secs,
            env: serde_json::from_str(&self.env).unwrap_or_default(),
            startup_command: self.startup_command,
            terminal_profile_id: self.terminal_profile_id,
            color: self.color,
            notes: self.notes,
            favorite: self.favorite,
            os_hint: self.os_hint,
            tags,
            created_at: self.created_at,
            updated_at: self.updated_at,
        }
    }
}

/// Connection settings after inheritance from groups and identity.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ResolvedHost {
    pub host_id: String,
    pub name: String,
    pub address: String,
    pub port: u16,
    pub username: String,
    pub auth_method: AuthMethod,
    pub key_id: Option<String>,
    #[serde(skip)]
    #[ts(skip)]
    pub password_secret_id: Option<String>,
    pub jump_host_id: Option<String>,
    pub agent_forwarding: bool,
    pub keepalive_secs: Option<u32>,
    pub env: BTreeMap<String, String>,
    pub startup_command: Option<String>,
}

// ---------------------------------------------------------------- port forwards

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum ForwardKind {
    Local,
    Remote,
    Dynamic,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct PortForward {
    pub id: String,
    pub host_id: String,
    pub kind: ForwardKind,
    pub bind_address: String,
    pub bind_port: i64,
    pub target_host: Option<String>,
    pub target_port: Option<i64>,
    pub auto_start: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct PortForwardInput {
    pub host_id: String,
    pub kind: ForwardKind,
    pub bind_address: Option<String>,
    pub bind_port: i64,
    pub target_host: Option<String>,
    pub target_port: Option<i64>,
    #[serde(default)]
    pub auto_start: bool,
}

#[derive(FromRow)]
struct ForwardRow {
    id: String,
    host_id: String,
    kind: String,
    bind_address: String,
    bind_port: i64,
    target_host: Option<String>,
    target_port: Option<i64>,
    auto_start: bool,
}

impl From<ForwardRow> for PortForward {
    fn from(r: ForwardRow) -> Self {
        let kind = match r.kind.as_str() {
            "remote" => ForwardKind::Remote,
            "dynamic" => ForwardKind::Dynamic,
            _ => ForwardKind::Local,
        };
        PortForward {
            id: r.id,
            host_id: r.host_id,
            kind,
            bind_address: r.bind_address,
            bind_port: r.bind_port,
            target_host: r.target_host,
            target_port: r.target_port,
            auto_start: r.auto_start,
        }
    }
}

fn forward_kind_str(k: ForwardKind) -> &'static str {
    match k {
        ForwardKind::Local => "local",
        ForwardKind::Remote => "remote",
        ForwardKind::Dynamic => "dynamic",
    }
}

fn validate_port(p: Option<i64>) -> Result<()> {
    match p {
        Some(v) if !(1..=65535).contains(&v) => Err(CoreError::Invalid(format!("port {v}"))),
        _ => Ok(()),
    }
}

fn non_empty(field: &str, v: &str) -> Result<()> {
    if v.trim().is_empty() {
        Err(CoreError::Invalid(format!("{field} is required")))
    } else {
        Ok(())
    }
}

const HOST_COLUMNS: &str =
    "id, group_id, name, address, port, username, auth_method, identity_id, key_id,
    password_secret_id, jump_host_id, agent_forwarding, keepalive_secs, env, startup_command,
    terminal_profile_id, color, notes, favorite, os_hint, created_at, updated_at";

impl Db {
    // ------------------------------------------------------------ groups

    pub async fn list_groups(&self) -> Result<Vec<Group>> {
        Ok(sqlx::query_as::<_, Group>(
            "SELECT id, parent_id, name, color, sort, default_port, default_username, default_identity_id
             FROM host_group ORDER BY sort, name COLLATE NOCASE",
        )
        .fetch_all(self.pool())
        .await?)
    }

    pub async fn get_group(&self, id: &str) -> Result<Group> {
        sqlx::query_as::<_, Group>(
            "SELECT id, parent_id, name, color, sort, default_port, default_username, default_identity_id
             FROM host_group WHERE id = ?",
        )
        .bind(id)
        .fetch_optional(self.pool())
        .await?
        .ok_or_else(|| CoreError::NotFound(format!("group {id}")))
    }

    async fn check_group_parent(&self, id: Option<&str>, parent: Option<&str>) -> Result<()> {
        let mut cur = parent.map(str::to_string);
        while let Some(p) = cur {
            if Some(p.as_str()) == id {
                return Err(CoreError::Invalid("group cycle".into()));
            }
            cur = self.get_group(&p).await?.parent_id;
        }
        Ok(())
    }

    pub async fn create_group(&self, input: GroupInput) -> Result<Group> {
        non_empty("name", &input.name)?;
        validate_port(input.default_port)?;
        self.check_group_parent(None, input.parent_id.as_deref())
            .await?;
        let id = new_id();
        let now = now_ms();
        sqlx::query(
            "INSERT INTO host_group(id, parent_id, name, color, sort, default_port, default_username,
             default_identity_id, created_at, updated_at) VALUES(?,?,?,?,?,?,?,?,?,?)",
        )
        .bind(&id)
        .bind(&input.parent_id)
        .bind(input.name.trim())
        .bind(&input.color)
        .bind(input.sort.unwrap_or(0))
        .bind(input.default_port)
        .bind(&input.default_username)
        .bind(&input.default_identity_id)
        .bind(now)
        .bind(now)
        .execute(self.pool())
        .await?;
        self.get_group(&id).await
    }

    pub async fn update_group(&self, id: &str, input: GroupInput) -> Result<Group> {
        non_empty("name", &input.name)?;
        validate_port(input.default_port)?;
        self.check_group_parent(Some(id), input.parent_id.as_deref())
            .await?;
        let res = sqlx::query(
            "UPDATE host_group SET parent_id=?, name=?, color=?, sort=?, default_port=?, default_username=?,
             default_identity_id=?, updated_at=? WHERE id=?",
        )
        .bind(&input.parent_id)
        .bind(input.name.trim())
        .bind(&input.color)
        .bind(input.sort.unwrap_or(0))
        .bind(input.default_port)
        .bind(&input.default_username)
        .bind(&input.default_identity_id)
        .bind(now_ms())
        .bind(id)
        .execute(self.pool())
        .await?;
        if res.rows_affected() == 0 {
            return Err(CoreError::NotFound(format!("group {id}")));
        }
        self.get_group(id).await
    }

    /// Deletes a group. Subgroups follow the same mode recursively.
    pub async fn delete_group(&self, id: &str, mode: GroupDeleteMode) -> Result<()> {
        let group = self.get_group(id).await?;
        let mut tx = self.pool().begin().await?;
        match mode {
            GroupDeleteMode::MoveToParent => {
                sqlx::query("UPDATE host SET group_id = ? WHERE group_id = ?")
                    .bind(&group.parent_id)
                    .bind(id)
                    .execute(&mut *tx)
                    .await?;
                sqlx::query("UPDATE host_group SET parent_id = ? WHERE parent_id = ?")
                    .bind(&group.parent_id)
                    .bind(id)
                    .execute(&mut *tx)
                    .await?;
            }
            GroupDeleteMode::DeleteHosts => {
                const SUB: &str = "WITH RECURSIVE sub(id) AS (SELECT ? UNION ALL SELECT g.id FROM host_group g JOIN sub ON g.parent_id = sub.id)";
                // The hosts' own secrets and those of their Minecraft servers
                // (deleted with them) must not stay behind in the vault.
                let secrets: Vec<(String,)> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
                    "{SUB}, gone(id) AS (SELECT id FROM host WHERE group_id IN (SELECT id FROM sub))
                     SELECT password_secret_id FROM host WHERE id IN gone AND password_secret_id IS NOT NULL
                     UNION SELECT sudo_secret_id FROM host WHERE id IN gone AND sudo_secret_id IS NOT NULL
                     UNION SELECT password_secret_id FROM minecraft_server WHERE host_id IN gone AND password_secret_id IS NOT NULL
                     UNION SELECT password_secret_id FROM vnc_desktop WHERE host_id IN gone AND password_secret_id IS NOT NULL"
                )))
                .bind(id)
                .fetch_all(&mut *tx)
                .await?;
                sqlx::query(sqlx::AssertSqlSafe(format!(
                    "{SUB} DELETE FROM host WHERE group_id IN (SELECT id FROM sub)"
                )))
                .bind(id)
                .execute(&mut *tx)
                .await?;
                for (sid,) in secrets {
                    sqlx::query("DELETE FROM secret WHERE id = ?")
                        .bind(sid)
                        .execute(&mut *tx)
                        .await?;
                }
            }
        }
        sqlx::query("DELETE FROM host_group WHERE id = ?")
            .bind(id)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        Ok(())
    }

    // ------------------------------------------------------------ identities

    /// Prepares a password change without touching the old secret: a new
    /// password gets a new secret; the old one is deleted only after the
    /// owning row was written (see `finish_password`).
    pub(crate) async fn stage_password(
        &self,
        vault: &UnlockedVault,
        current: Option<String>,
        password: Option<&str>,
        clear: bool,
        secret_kind: &str,
    ) -> Result<(Option<String>, Option<String>, Option<String>)> {
        if clear {
            return Ok((None, None, current));
        }
        match password {
            Some(pw) => {
                let new = self.put_secret(vault, secret_kind, pw.as_bytes()).await?;
                Ok((Some(new.clone()), Some(new), current))
            }
            None => Ok((current, None, None)),
        }
    }

    pub(crate) async fn finish_password<T>(
        &self,
        written: Result<T>,
        created: Option<String>,
        stale: Option<String>,
    ) -> Result<T> {
        match written {
            Ok(v) => {
                if let Some(old) = stale {
                    let _ = self.delete_secret(&old).await;
                }
                Ok(v)
            }
            Err(e) => {
                if let Some(new) = created {
                    let _ = self.delete_secret(&new).await;
                }
                Err(e)
            }
        }
    }

    pub async fn list_identities(&self) -> Result<Vec<Identity>> {
        let rows = sqlx::query_as::<_, IdentityRow>(
            "SELECT id, name, username, auth_method, key_id, password_secret_id FROM identity ORDER BY name COLLATE NOCASE",
        )
        .fetch_all(self.pool())
        .await?;
        Ok(rows.into_iter().map(Into::into).collect())
    }

    async fn identity_row(&self, id: &str) -> Result<IdentityRow> {
        sqlx::query_as::<_, IdentityRow>(
            "SELECT id, name, username, auth_method, key_id, password_secret_id FROM identity WHERE id = ?",
        )
        .bind(id)
        .fetch_optional(self.pool())
        .await?
        .ok_or_else(|| CoreError::NotFound(format!("identity {id}")))
    }

    pub async fn get_identity(&self, id: &str) -> Result<Identity> {
        Ok(self.identity_row(id).await?.into())
    }

    pub async fn save_identity(
        &self,
        vault: &UnlockedVault,
        id: Option<&str>,
        input: IdentityInput,
    ) -> Result<Identity> {
        non_empty("name", &input.name)?;
        non_empty("username", &input.username)?;
        let method = input.auth_method.unwrap_or(AuthMethod::Ask);
        if method == AuthMethod::Identity {
            return Err(CoreError::Invalid(
                "identity cannot use identity auth".into(),
            ));
        }
        let existing = match id {
            Some(id) => Some(self.identity_row(id).await?),
            None => None,
        };
        let (secret, created, stale) = self
            .stage_password(
                vault,
                existing.as_ref().and_then(|r| r.password_secret_id.clone()),
                input.password.as_deref(),
                input.clear_password,
                kind::PASSWORD,
            )
            .await?;
        let now = now_ms();
        let written: Result<String> = async {
        Ok(match id {
            Some(id) => {
                sqlx::query(
                    "UPDATE identity SET name=?, username=?, auth_method=?, key_id=?, password_secret_id=?, updated_at=? WHERE id=?",
                )
                .bind(input.name.trim())
                .bind(input.username.trim())
                .bind(method.as_str())
                .bind(&input.key_id)
                .bind(&secret)
                .bind(now)
                .bind(id)
                .execute(self.pool())
                .await?;
                id.to_string()
            }
            None => {
                let id = new_id();
                sqlx::query(
                    "INSERT INTO identity(id, name, username, auth_method, key_id, password_secret_id, created_at, updated_at)
                     VALUES(?,?,?,?,?,?,?,?)",
                )
                .bind(&id)
                .bind(input.name.trim())
                .bind(input.username.trim())
                .bind(method.as_str())
                .bind(&input.key_id)
                .bind(&secret)
                .bind(now)
                .bind(now)
                .execute(self.pool())
                .await?;
                id
            }
        })
        }
        .await;
        let id = self.finish_password(written, created, stale).await?;
        self.get_identity(&id).await
    }

    pub async fn delete_identity(&self, id: &str) -> Result<()> {
        let row = self.identity_row(id).await?;
        sqlx::query("DELETE FROM identity WHERE id = ?")
            .bind(id)
            .execute(self.pool())
            .await?;
        if let Some(s) = row.password_secret_id {
            self.delete_secret(&s).await?;
        }
        Ok(())
    }

    // ------------------------------------------------------------ tags

    pub async fn list_tags(&self) -> Result<Vec<String>> {
        let rows: Vec<(String,)> = sqlx::query_as(
            "SELECT DISTINCT t.name FROM tag t JOIN host_tag ht ON ht.tag_id = t.id ORDER BY t.name COLLATE NOCASE",
        )
        .fetch_all(self.pool())
        .await?;
        Ok(rows.into_iter().map(|(n,)| n).collect())
    }

    async fn host_tags(&self, host_id: &str) -> Result<Vec<String>> {
        let rows: Vec<(String,)> = sqlx::query_as(
            "SELECT t.name FROM tag t JOIN host_tag ht ON ht.tag_id = t.id WHERE ht.host_id = ? ORDER BY t.name COLLATE NOCASE",
        )
        .bind(host_id)
        .fetch_all(self.pool())
        .await?;
        Ok(rows.into_iter().map(|(n,)| n).collect())
    }

    async fn set_host_tags(&self, host_id: &str, tags: &[String]) -> Result<()> {
        sqlx::query("DELETE FROM host_tag WHERE host_id = ?")
            .bind(host_id)
            .execute(self.pool())
            .await?;
        let mut seen = HashSet::new();
        for t in tags.iter().map(|t| t.trim()).filter(|t| !t.is_empty()) {
            if !seen.insert(t.to_lowercase()) {
                continue;
            }
            sqlx::query("INSERT INTO tag(id, name) VALUES(?, ?) ON CONFLICT(name) DO NOTHING")
                .bind(new_id())
                .bind(t)
                .execute(self.pool())
                .await?;
            sqlx::query("INSERT INTO host_tag(host_id, tag_id) SELECT ?, id FROM tag WHERE name = ? COLLATE NOCASE")
                .bind(host_id)
                .bind(t)
                .execute(self.pool())
                .await?;
        }
        Ok(())
    }

    // ------------------------------------------------------------ hosts

    async fn host_row(&self, id: &str) -> Result<HostRow> {
        sqlx::query_as::<_, HostRow>(sqlx::AssertSqlSafe(format!(
            "SELECT {HOST_COLUMNS} FROM host WHERE id = ?"
        )))
        .bind(id)
        .fetch_optional(self.pool())
        .await?
        .ok_or_else(|| CoreError::NotFound(format!("host {id}")))
    }

    pub async fn get_host(&self, id: &str) -> Result<Host> {
        let row = self.host_row(id).await?;
        let tags = self.host_tags(id).await?;
        Ok(row.into_host(tags))
    }

    pub async fn list_hosts(&self) -> Result<Vec<Host>> {
        let rows = sqlx::query_as::<_, HostRow>(sqlx::AssertSqlSafe(format!(
            "SELECT {HOST_COLUMNS} FROM host ORDER BY name COLLATE NOCASE"
        )))
        .fetch_all(self.pool())
        .await?;
        let pairs: Vec<(String, String)> = sqlx::query_as(
            "SELECT ht.host_id, t.name FROM host_tag ht JOIN tag t ON t.id = ht.tag_id ORDER BY t.name COLLATE NOCASE",
        )
        .fetch_all(self.pool())
        .await?;
        let mut tags: std::collections::HashMap<String, Vec<String>> = Default::default();
        for (h, t) in pairs {
            tags.entry(h).or_default().push(t);
        }
        Ok(rows
            .into_iter()
            .map(|r| {
                let t = tags.remove(&r.id).unwrap_or_default();
                r.into_host(t)
            })
            .collect())
    }

    async fn check_jump(&self, id: Option<&str>, jump: Option<&str>) -> Result<()> {
        let mut cur = jump.map(str::to_string);
        let mut seen = HashSet::new();
        while let Some(j) = cur {
            if Some(j.as_str()) == id || !seen.insert(j.clone()) {
                return Err(CoreError::Invalid("jump host cycle".into()));
            }
            cur = self.host_row(&j).await?.jump_host_id;
        }
        Ok(())
    }

    pub async fn save_host(
        &self,
        vault: &UnlockedVault,
        id: Option<&str>,
        input: HostInput,
    ) -> Result<Host> {
        non_empty("name", &input.name)?;
        non_empty("address", &input.address)?;
        validate_port(input.port)?;
        self.check_jump(id, input.jump_host_id.as_deref()).await?;
        let existing = match id {
            Some(id) => Some(self.host_row(id).await?),
            None => None,
        };
        let (secret, created, stale) = self
            .stage_password(
                vault,
                existing.as_ref().and_then(|r| r.password_secret_id.clone()),
                input.password.as_deref(),
                input.clear_password,
                kind::PASSWORD,
            )
            .await?;
        let env = serde_json::to_string(&input.env)?;
        let now = now_ms();
        let host_id = id.map(str::to_string).unwrap_or_else(new_id);
        let sql = if existing.is_some() {
            "UPDATE host SET group_id=?, name=?, address=?, port=?, username=?, auth_method=?, identity_id=?, key_id=?,
             password_secret_id=?, jump_host_id=?, agent_forwarding=?, keepalive_secs=?, env=?, startup_command=?,
             terminal_profile_id=?, color=?, notes=?, favorite=?, os_hint=?, updated_at=? WHERE id=?"
        } else {
            "INSERT INTO host(group_id, name, address, port, username, auth_method, identity_id, key_id,
             password_secret_id, jump_host_id, agent_forwarding, keepalive_secs, env, startup_command,
             terminal_profile_id, color, notes, favorite, os_hint, updated_at, id, created_at)
             VALUES(?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?)"
        };
        let mut q = sqlx::query(sql)
            .bind(&input.group_id)
            .bind(input.name.trim())
            .bind(input.address.trim())
            .bind(input.port)
            .bind(
                input
                    .username
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty()),
            )
            .bind(input.auth_method.map(AuthMethod::as_str))
            .bind(&input.identity_id)
            .bind(&input.key_id)
            .bind(&secret)
            .bind(&input.jump_host_id)
            .bind(input.agent_forwarding)
            .bind(input.keepalive_secs)
            .bind(env)
            .bind(&input.startup_command)
            .bind(&input.terminal_profile_id)
            .bind(&input.color)
            .bind(&input.notes)
            .bind(input.favorite)
            .bind(&input.os_hint)
            .bind(now)
            .bind(&host_id);
        if existing.is_none() {
            q = q.bind(now);
        }
        let written = q.execute(self.pool()).await.map(|_| ()).map_err(Into::into);
        self.finish_password(written, created, stale).await?;
        self.set_host_tags(&host_id, &input.tags).await?;
        self.get_host(&host_id).await
    }

    /// Secret id of the host's own password, if any.
    pub async fn host_password_secret(&self, id: &str) -> Result<Option<String>> {
        Ok(self.host_row(id).await?.password_secret_id)
    }

    pub async fn set_favorite(&self, id: &str, favorite: bool) -> Result<()> {
        sqlx::query("UPDATE host SET favorite = ?, updated_at = ? WHERE id = ?")
            .bind(favorite)
            .bind(now_ms())
            .bind(id)
            .execute(self.pool())
            .await?;
        Ok(())
    }

    pub async fn move_hosts(&self, ids: &[String], group_id: Option<&str>) -> Result<()> {
        for id in ids {
            sqlx::query("UPDATE host SET group_id = ?, updated_at = ? WHERE id = ?")
                .bind(group_id)
                .bind(now_ms())
                .bind(id)
                .execute(self.pool())
                .await?;
        }
        Ok(())
    }

    pub async fn delete_host(&self, id: &str) -> Result<()> {
        self.host_row(id).await?;
        // One transaction: the secrets read are exactly the ones of the rows
        // deleted (its own and those of its Minecraft servers, which go with
        // it), even if a save changes one meanwhile.
        let mut tx = self.pool().begin().await?;
        let secrets: Vec<(String,)> = sqlx::query_as(
            "SELECT password_secret_id FROM host WHERE id = ?1 AND password_secret_id IS NOT NULL
             UNION SELECT sudo_secret_id FROM host WHERE id = ?1 AND sudo_secret_id IS NOT NULL
             UNION SELECT password_secret_id FROM minecraft_server WHERE host_id = ?1 AND password_secret_id IS NOT NULL
             UNION SELECT password_secret_id FROM vnc_desktop WHERE host_id = ?1 AND password_secret_id IS NOT NULL",
        )
        .bind(id)
        .fetch_all(&mut *tx)
        .await?;
        sqlx::query("DELETE FROM host WHERE id = ?")
            .bind(id)
            .execute(&mut *tx)
            .await?;
        for (sid,) in secrets {
            sqlx::query("DELETE FROM secret WHERE id = ?")
                .bind(sid)
                .execute(&mut *tx)
                .await?;
        }
        tx.commit().await?;
        Ok(())
    }

    /// Secret id of the host's remembered sudo password.
    pub async fn host_sudo_secret(&self, id: &str) -> Result<Option<String>> {
        let row: Option<(Option<String>,)> =
            sqlx::query_as("SELECT sudo_secret_id FROM host WHERE id = ?")
                .bind(id)
                .fetch_optional(self.pool())
                .await?;
        Ok(row.and_then(|(s,)| s))
    }

    /// Remembers (`Some`) or forgets (`None`) the host's sudo password.
    pub async fn set_host_sudo_password(
        &self,
        vault: &kiitos_vault::UnlockedVault,
        id: &str,
        password: Option<&[u8]>,
    ) -> Result<()> {
        let existing = self.host_sudo_secret(id).await?;
        match (password, existing) {
            (Some(pw), existing) => {
                let sid = self
                    .upsert_secret(
                        vault,
                        existing.as_deref(),
                        crate::secrets::kind::PASSWORD,
                        pw,
                    )
                    .await?;
                sqlx::query("UPDATE host SET sudo_secret_id = ? WHERE id = ?")
                    .bind(sid)
                    .bind(id)
                    .execute(self.pool())
                    .await?;
            }
            (None, Some(sid)) => {
                sqlx::query("UPDATE host SET sudo_secret_id = NULL WHERE id = ?")
                    .bind(id)
                    .execute(self.pool())
                    .await?;
                self.delete_secret(&sid).await?;
            }
            (None, None) => {}
        }
        Ok(())
    }

    /// Applies inheritance: host → identity → group chain → defaults.
    pub async fn resolve_host(&self, id: &str) -> Result<ResolvedHost> {
        let h = self.host_row(id).await?;
        let mut port = h.port;
        let mut identity_id = h.identity_id.clone();
        let mut group_username: Option<String> = None;
        let mut group = h.group_id.clone();
        while let Some(gid) = group {
            let g = self.get_group(&gid).await?;
            port = port.or(g.default_port);
            group_username = group_username.or(g.default_username);
            identity_id = identity_id.or(g.default_identity_id);
            group = g.parent_id;
        }
        // Precedence: host → identity → group defaults.
        let mut username = h.username.clone();
        let mut method = h.auth_method.as_deref().and_then(AuthMethod::parse);
        let mut key_id = h.key_id.clone();
        let mut password = h.password_secret_id.clone();
        if let Some(iid) = identity_id.as_deref()
            && (method.is_none() || method == Some(AuthMethod::Identity))
        {
            let ident = self.identity_row(iid).await?;
            username = username.or(Some(ident.username));
            method = AuthMethod::parse(&ident.auth_method);
            key_id = key_id.or(ident.key_id);
            password = password.or(ident.password_secret_id);
        }
        let username = username.or(group_username);
        let method = match method {
            Some(AuthMethod::Identity) | None => {
                if key_id.is_some() {
                    AuthMethod::Key
                } else if password.is_some() {
                    AuthMethod::Password
                } else {
                    AuthMethod::Agent
                }
            }
            Some(m) => m,
        };
        let port = u16::try_from(port.unwrap_or(i64::from(DEFAULT_PORT))).unwrap_or(DEFAULT_PORT);
        Ok(ResolvedHost {
            host_id: h.id,
            name: h.name,
            address: h.address,
            port,
            username: username.unwrap_or_else(|| "root".to_string()),
            auth_method: method,
            key_id,
            password_secret_id: password,
            jump_host_id: h.jump_host_id,
            agent_forwarding: h.agent_forwarding,
            keepalive_secs: h.keepalive_secs.and_then(|k| u32::try_from(k).ok()),
            env: serde_json::from_str(&h.env).unwrap_or_default(),
            startup_command: h.startup_command,
        })
    }

    // ------------------------------------------------------------ port forwards

    pub async fn list_forwards(&self, host_id: Option<&str>) -> Result<Vec<PortForward>> {
        let rows = match host_id {
            Some(h) => {
                sqlx::query_as::<_, ForwardRow>(
                    "SELECT id, host_id, kind, bind_address, bind_port, target_host, target_port, auto_start
                     FROM port_forward WHERE host_id = ? ORDER BY bind_port",
                )
                .bind(h)
                .fetch_all(self.pool())
                .await?
            }
            None => {
                sqlx::query_as::<_, ForwardRow>(
                    "SELECT id, host_id, kind, bind_address, bind_port, target_host, target_port, auto_start
                     FROM port_forward ORDER BY bind_port",
                )
                .fetch_all(self.pool())
                .await?
            }
        };
        Ok(rows.into_iter().map(Into::into).collect())
    }

    pub async fn get_forward(&self, id: &str) -> Result<PortForward> {
        sqlx::query_as::<_, ForwardRow>(
            "SELECT id, host_id, kind, bind_address, bind_port, target_host, target_port, auto_start
             FROM port_forward WHERE id = ?",
        )
        .bind(id)
        .fetch_optional(self.pool())
        .await?
        .map(Into::into)
        .ok_or_else(|| CoreError::NotFound(format!("forward {id}")))
    }

    pub async fn save_forward(
        &self,
        id: Option<&str>,
        input: PortForwardInput,
    ) -> Result<PortForward> {
        validate_port(Some(input.bind_port))?;
        validate_port(input.target_port)?;
        if input.kind != ForwardKind::Dynamic
            && (input.target_host.is_none() || input.target_port.is_none())
        {
            return Err(CoreError::Invalid("target required".into()));
        }
        let bind = input.bind_address.unwrap_or_else(|| "127.0.0.1".into());
        let now = now_ms();
        let fid = id.map(str::to_string).unwrap_or_else(new_id);
        if id.is_some() {
            sqlx::query(
                "UPDATE port_forward SET host_id=?, kind=?, bind_address=?, bind_port=?, target_host=?, target_port=?,
                 auto_start=?, updated_at=? WHERE id=?",
            )
            .bind(&input.host_id)
            .bind(forward_kind_str(input.kind))
            .bind(&bind)
            .bind(input.bind_port)
            .bind(&input.target_host)
            .bind(input.target_port)
            .bind(input.auto_start)
            .bind(now)
            .bind(&fid)
            .execute(self.pool())
            .await?;
        } else {
            sqlx::query(
                "INSERT INTO port_forward(id, host_id, kind, bind_address, bind_port, target_host, target_port,
                 auto_start, created_at, updated_at) VALUES(?,?,?,?,?,?,?,?,?,?)",
            )
            .bind(&fid)
            .bind(&input.host_id)
            .bind(forward_kind_str(input.kind))
            .bind(&bind)
            .bind(input.bind_port)
            .bind(&input.target_host)
            .bind(input.target_port)
            .bind(input.auto_start)
            .bind(now)
            .bind(now)
            .execute(self.pool())
            .await?;
        }
        self.get_forward(&fid).await
    }

    pub async fn delete_forward(&self, id: &str) -> Result<()> {
        sqlx::query("DELETE FROM port_forward WHERE id = ?")
            .bind(id)
            .execute(self.pool())
            .await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use kiitos_vault::KdfParams;

    async fn setup() -> (Db, UnlockedVault) {
        let db = Db::memory().await.unwrap();
        let v = db
            .create_vault(b"pw", KdfParams::insecure_for_tests())
            .await
            .unwrap();
        (db, v)
    }

    fn host(name: &str) -> HostInput {
        HostInput {
            name: name.into(),
            address: format!("{name}.example.com"),
            ..Default::default()
        }
    }

    #[tokio::test]
    async fn inheritance_from_groups_and_identity() {
        let (db, v) = setup().await;
        let ident = db
            .save_identity(
                &v,
                None,
                IdentityInput {
                    name: "ops".into(),
                    username: "operador".into(),
                    auth_method: Some(AuthMethod::Password),
                    password: Some("pw".into()),
                    ..Default::default()
                },
            )
            .await
            .unwrap();
        let root = db
            .create_group(GroupInput {
                name: "Prod".into(),
                default_port: Some(2222),
                ..Default::default()
            })
            .await
            .unwrap();
        let child = db
            .create_group(GroupInput {
                name: "Web".into(),
                parent_id: Some(root.id.clone()),
                default_identity_id: Some(ident.id.clone()),
                ..Default::default()
            })
            .await
            .unwrap();
        let mut input = host("web-01");
        input.group_id = Some(child.id.clone());
        input.tags = vec!["web".into(), "Web".into(), "nginx".into()];
        let h = db.save_host(&v, None, input).await.unwrap();
        assert_eq!(h.tags, vec!["nginx".to_string(), "web".to_string()]);
        let r = db.resolve_host(&h.id).await.unwrap();
        assert_eq!(r.port, 2222);
        assert_eq!(r.username, "operador");
        assert_eq!(r.auth_method, AuthMethod::Password);
        assert!(r.password_secret_id.is_some());
    }

    #[tokio::test]
    async fn host_password_lifecycle_and_defaults() {
        let (db, v) = setup().await;
        let mut input = host("a");
        input.password = Some("x".into());
        let h = db.save_host(&v, None, input.clone()).await.unwrap();
        assert!(h.has_password);
        let r = db.resolve_host(&h.id).await.unwrap();
        assert_eq!(
            (r.port, r.username.as_str(), r.auth_method),
            (22, "root", AuthMethod::Password)
        );
        input.password = None;
        input.clear_password = true;
        let h = db.save_host(&v, Some(&h.id), input).await.unwrap();
        assert!(!h.has_password);
        assert_eq!(
            db.resolve_host(&h.id).await.unwrap().auth_method,
            AuthMethod::Agent
        );
    }

    #[tokio::test]
    async fn jump_cycles_and_group_cycles_are_rejected() {
        let (db, v) = setup().await;
        let a = db.save_host(&v, None, host("a")).await.unwrap();
        let mut bi = host("b");
        bi.jump_host_id = Some(a.id.clone());
        let b = db.save_host(&v, None, bi).await.unwrap();
        let mut ai = host("a");
        ai.jump_host_id = Some(b.id.clone());
        assert!(db.save_host(&v, Some(&a.id), ai).await.is_err());

        let g1 = db
            .create_group(GroupInput {
                name: "g1".into(),
                ..Default::default()
            })
            .await
            .unwrap();
        let g2 = db
            .create_group(GroupInput {
                name: "g2".into(),
                parent_id: Some(g1.id.clone()),
                ..Default::default()
            })
            .await
            .unwrap();
        let bad = GroupInput {
            name: "g1".into(),
            parent_id: Some(g2.id.clone()),
            ..Default::default()
        };
        assert!(db.update_group(&g1.id, bad).await.is_err());
    }

    #[tokio::test]
    async fn delete_group_modes() {
        let (db, v) = setup().await;
        let parent = db
            .create_group(GroupInput {
                name: "p".into(),
                ..Default::default()
            })
            .await
            .unwrap();
        let g = db
            .create_group(GroupInput {
                name: "g".into(),
                parent_id: Some(parent.id.clone()),
                ..Default::default()
            })
            .await
            .unwrap();
        let mut hi = host("h");
        hi.group_id = Some(g.id.clone());
        let h = db.save_host(&v, None, hi.clone()).await.unwrap();
        db.delete_group(&g.id, GroupDeleteMode::MoveToParent)
            .await
            .unwrap();
        assert_eq!(
            db.get_host(&h.id).await.unwrap().group_id,
            Some(parent.id.clone())
        );
        db.delete_group(&parent.id, GroupDeleteMode::DeleteHosts)
            .await
            .unwrap();
        assert!(db.get_host(&h.id).await.is_err());
    }

    #[tokio::test]
    async fn forwards_validation() {
        let (db, v) = setup().await;
        let h = db.save_host(&v, None, host("h")).await.unwrap();
        let bad = PortForwardInput {
            host_id: h.id.clone(),
            kind: ForwardKind::Local,
            bind_address: None,
            bind_port: 5433,
            target_host: None,
            target_port: None,
            auto_start: false,
        };
        assert!(db.save_forward(None, bad.clone()).await.is_err());
        let ok = PortForwardInput {
            kind: ForwardKind::Dynamic,
            ..bad
        };
        let f = db.save_forward(None, ok).await.unwrap();
        assert_eq!(f.bind_address, "127.0.0.1");
        assert_eq!(db.list_forwards(Some(&h.id)).await.unwrap().len(), 1);
    }

    #[tokio::test]
    async fn identity_username_beats_group_default() {
        let (db, v) = setup().await;
        let ident = db
            .save_identity(
                &v,
                None,
                IdentityInput {
                    name: "ops".into(),
                    username: "operador".into(),
                    auth_method: Some(AuthMethod::Agent),
                    ..Default::default()
                },
            )
            .await
            .unwrap();
        let g = db
            .create_group(GroupInput {
                name: "g".into(),
                default_username: Some("root".into()),
                default_identity_id: Some(ident.id.clone()),
                ..Default::default()
            })
            .await
            .unwrap();
        let mut hi = host("h");
        hi.group_id = Some(g.id.clone());
        let h = db.save_host(&v, None, hi).await.unwrap();
        assert_eq!(db.resolve_host(&h.id).await.unwrap().username, "operador");
    }

    #[tokio::test]
    async fn failed_save_keeps_the_old_password() {
        let (db, v) = setup().await;
        let mut input = host("h");
        input.password = Some("old".into());
        let h = db.save_host(&v, None, input.clone()).await.unwrap();
        let before = db.host_password_secret(&h.id).await.unwrap().unwrap();
        input.password = Some("new".into());
        input.terminal_profile_id = Some("missing-profile".into());
        assert!(db.save_host(&v, Some(&h.id), input).await.is_err());
        let after = db.host_password_secret(&h.id).await.unwrap().unwrap();
        assert_eq!(before, after);
        assert_eq!(db.get_secret(&v, &after).await.unwrap().as_slice(), b"old");
    }
}
