//! Encrypted vault backups (`.kiitosbak`), see `docs/adr/0009-respaldo-cifrado.md`.
//!
//! File layout: `MAGIC`, header length (u32 little endian), header JSON, then
//! the ciphertext. The ciphertext is XChaCha20-Poly1305 with a key stretched
//! from the backup password (Argon2id); `MAGIC` plus the header bytes are the
//! associated data, so any change to them is detected.
//!
//! The plaintext is the vault data key (32 bytes) followed by a SQLite
//! snapshot of the database without history tables and without the vault
//! metadata. Restoring either adopts that data key (replace) or re-seals the
//! new secrets with the local one (merge).

use std::path::{Path, PathBuf};

use kiitos_vault::secrecy::ExposeSecret;
use kiitos_vault::{KdfParams, PasswordSealed, Sealed, UnlockedVault, VaultMeta};
use serde::{Deserialize, Serialize};
use sqlx::Connection;
use sqlx::sqlite::{SqliteConnectOptions, SqliteConnection};
use ts_rs::TS;
use zeroize::Zeroizing;

use crate::{CoreError, Db, Result, new_id, now_ms};

pub const MAGIC: &[u8] = b"KIITOSBAK\n";
pub const FORMAT_VERSION: u32 = 1;
const DEK_LEN: usize = 32;
/// Upper bounds for the Argon2id cost read from a backup header (1 GiB,
/// 16 iterations, 8 lanes); Kiitos writes 64 MiB, 3 and 1.
const MAX_KDF_MEMORY_KIB: u32 = 1024 * 1024;
const MAX_KDF_ITERATIONS: u32 = 16;
const MAX_KDF_LANES: u32 = 8;
/// Refuse headers larger than this (a real one is a few hundred bytes).
const MAX_HEADER: usize = 64 * 1024;

/// Tables copied into a backup, parents before children.
pub const BACKUP_TABLES: &[&str] = &[
    "secret",
    "setting",
    "ssh_key",
    "identity",
    "host_group",
    "terminal_profile",
    "host",
    "tag",
    "host_tag",
    "port_forward",
    "known_host",
    "local_shell",
    "sftp_bookmark",
    "notification_channel",
    "monitor",
    "monitor_channel",
    "zabbix_server",
    "zabbix_link",
    "snippet",
    "automation",
    "automation_step",
    "log_favorite",
    "minecraft_server",
    "vnc_desktop",
    "vnc_mosaic",
    "vnc_mosaic_item",
    "saved_workspace",
];

/// Tables left out: vault metadata (rewrapped on restore),
/// history and the tabs of this computer.
pub const EXCLUDED_TABLES: &[&str] = &[
    "vault_meta",
    "transfer_log",
    "check_result",
    "check_rollup",
    "monitor_event",
    "app_session",
    "automation_run_host",
    "automation_run",
    "audit_log",
    "minecraft_history",
    "last_session",
];

/// Columns that reference `secret(id)`.
const SECRET_REFS: &[(&str, &str)] = &[
    ("ssh_key", "private_secret_id"),
    ("ssh_key", "passphrase_secret_id"),
    ("identity", "password_secret_id"),
    ("host", "password_secret_id"),
    ("host", "sudo_secret_id"),
    ("minecraft_server", "password_secret_id"),
    ("vnc_desktop", "password_secret_id"),
    ("notification_channel", "secret_id"),
    ("monitor", "secret_id"),
    ("zabbix_server", "token_secret_id"),
];

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Header {
    format: String,
    format_version: u32,
    created_at: i64,
    app_version: String,
    schema_version: i64,
    #[serde(flatten)]
    sealed: PasswordSealed,
}

/// What the interface shows about a backup file.
#[derive(Debug, Clone, Serialize, TS)]
#[ts(export)]
pub struct BackupInfo {
    pub created_at: i64,
    pub app_version: String,
}

/// A decrypted backup, ready to preview or restore.
pub struct OpenedBackup {
    pub info: BackupInfo,
    pub vault: UnlockedVault,
    pub schema_version: i64,
    pub db: Zeroizing<Vec<u8>>,
}

impl std::fmt::Debug for OpenedBackup {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("OpenedBackup")
            .field("info", &self.info)
            .finish_non_exhaustive()
    }
}

#[derive(Debug, Clone, Serialize, TS)]
#[ts(export)]
pub struct TableCount {
    pub table: String,
    /// Rows in the backup.
    pub in_backup: i64,
    /// Rows a merge would add (ids not present locally).
    pub new: i64,
}

#[derive(Debug, Clone, Serialize, TS)]
#[ts(export)]
pub struct RestorePreview {
    pub info: BackupInfo,
    pub tables: Vec<TableCount>,
    /// Hosts that exist locally under the same name with another id: a merge
    /// adds them as separate hosts.
    pub duplicate_hosts: Vec<String>,
}

#[derive(Debug, Clone, Default, Serialize, TS)]
#[ts(export)]
pub struct MergeReport {
    pub added: Vec<TableCount>,
    /// Rows dropped because what they point to was not merged.
    pub dropped: i64,
}

/// Removes a SQLite file and its WAL/SHM companions.
pub fn remove_db_files(path: &Path) {
    for suffix in ["", "-wal", "-shm", "-journal"] {
        let mut p = path.as_os_str().to_owned();
        p.push(suffix);
        let _ = std::fs::remove_file(PathBuf::from(p));
    }
}

/// Deletes a temporary database when dropped.
struct TempDb(PathBuf);

impl Drop for TempDb {
    fn drop(&mut self) {
        remove_db_files(&self.0);
    }
}

#[cfg(unix)]
fn restrict(path: &Path) {
    use std::os::unix::fs::PermissionsExt;
    let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600));
}

#[cfg(not(unix))]
fn restrict(_path: &Path) {}

/// Writes `bytes` to `path` readable only by the owner. The data goes to a
/// temporary file next to `path` that replaces it only once fully written,
/// so an existing file survives a failed write.
pub fn write_private(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let tmp = path.with_file_name(format!(".{name}.{}.tmp", new_id()));
    let result = (|| {
        let mut opts = std::fs::OpenOptions::new();
        opts.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            opts.mode(0o600);
        }
        let mut f = opts.open(&tmp)?;
        f.write_all(bytes)?;
        f.sync_all()?;
        drop(f);
        restrict(&tmp);
        std::fs::rename(&tmp, path)
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    result
}

async fn open_conn(path: &Path) -> Result<SqliteConnection> {
    let opts = SqliteConnectOptions::new()
        .filename(path)
        .foreign_keys(true);
    Ok(SqliteConnection::connect_with(&opts).await?)
}

fn sql_path(path: &Path) -> String {
    path.display().to_string()
}

/// Highest migration this build knows.
pub fn latest_schema() -> i64 {
    sqlx::migrate!("./migrations")
        .iter()
        .map(|m| m.version)
        .max()
        .unwrap_or(0)
}

impl Db {
    async fn schema_version(&self) -> Result<i64> {
        let (v,): (Option<i64>,) =
            sqlx::query_as("SELECT MAX(version) FROM _sqlx_migrations WHERE success = 1")
                .fetch_one(self.pool())
                .await?;
        Ok(v.unwrap_or(0))
    }

    /// Creates an encrypted backup. `work_dir` holds a temporary snapshot
    /// (deleted before returning) and must be private to the user.
    pub async fn create_backup(
        &self,
        vault: &UnlockedVault,
        password: &[u8],
        kdf: KdfParams,
        app_version: &str,
        work_dir: &Path,
    ) -> Result<Vec<u8>> {
        let tmp = TempDb(work_dir.join(format!(".kiitos-backup-{}.db", new_id())));
        sqlx::query("VACUUM INTO ?")
            .bind(sql_path(&tmp.0))
            .execute(self.pool())
            .await?;
        restrict(&tmp.0);
        {
            let mut conn = open_conn(&tmp.0).await?;
            for t in EXCLUDED_TABLES {
                sqlx::query(sqlx::AssertSqlSafe(format!("DELETE FROM {t}")))
                    .execute(&mut conn)
                    .await?;
            }
            // Settings that belong to this computer stay out of the file.
            sqlx::query(
                "UPDATE setting SET value = json_remove(value, '$.remember_on_device',
                 '$.start_with_system', '$.close_to_tray', '$.agent_path') WHERE key = 'app'",
            )
            .execute(&mut conn)
            .await?;
            sqlx::query("VACUUM").execute(&mut conn).await?;
            conn.close().await?;
        }
        let snapshot = Zeroizing::new(tokio::fs::read(&tmp.0).await.map_err(io)?);
        drop(tmp);

        let mut plain = Zeroizing::new(Vec::with_capacity(DEK_LEN + snapshot.len()));
        plain.extend_from_slice(vault.export_dek().expose_secret());
        plain.extend_from_slice(&snapshot);
        let mut header = Header {
            format: "kiitos-backup".into(),
            format_version: FORMAT_VERSION,
            created_at: now_ms(),
            app_version: app_version.to_string(),
            schema_version: self.schema_version().await?,
            sealed: PasswordSealed {
                kdf,
                salt: Vec::new(),
                nonce: Vec::new(),
                ciphertext: Vec::new(),
            },
        };
        // Salt and nonce are part of the header, which is the associated
        // data: they are chosen first and the payload is sealed against the
        // final header bytes.
        header.sealed = kiitos_vault::password_params(kdf)?;
        let header_json = serde_json::to_vec(&header)?;
        let aad = [MAGIC, &header_json].concat();
        let pw = Zeroizing::new(password.to_vec());
        let params = header.sealed.clone();
        let ciphertext = tokio::task::spawn_blocking(move || {
            kiitos_vault::seal_with_params(&pw, &params, &aad, &plain)
        })
        .await
        .map_err(|e| CoreError::Invalid(e.to_string()))??;
        let sealed = PasswordSealed {
            ciphertext,
            ..header.sealed.clone()
        };
        let len = u32::try_from(header_json.len()).map_err(|_| invalid("header too large"))?;
        let mut out =
            Vec::with_capacity(MAGIC.len() + 4 + header_json.len() + sealed.ciphertext.len());
        out.extend_from_slice(MAGIC);
        out.extend_from_slice(&len.to_le_bytes());
        out.extend_from_slice(&header_json);
        out.extend_from_slice(&sealed.ciphertext);
        Ok(out)
    }

    /// Compares a decrypted backup (written to `backup_db` and migrated by
    /// [`Db::open`]) with this database.
    pub async fn restore_preview(
        &self,
        backup_db: &Path,
        info: BackupInfo,
    ) -> Result<RestorePreview> {
        let mut conn = self.pool().acquire().await?;
        attach(&mut conn, backup_db).await?;
        let result = async {
            let mut tables = Vec::new();
            for t in BACKUP_TABLES {
                let (in_backup,): (i64,) =
                    sqlx::query_as(sqlx::AssertSqlSafe(format!("SELECT COUNT(*) FROM bk.{t}")))
                        .fetch_one(&mut *conn)
                        .await?;
                // Same rule as the merge: parts of existing records are not added.
                let owner = OWNERS
                    .iter()
                    .find(|(child, _, _)| child == t)
                    .map(|(_, col, parent)| format!(" AND (b.{col} IS NULL OR b.{col} NOT IN (SELECT id FROM main.{parent}))"))
                    .unwrap_or_default();
                let id = if *t == "known_host" {
                    " AND b.id NOT IN (SELECT id FROM main.known_host)"
                } else {
                    ""
                };
                let new_sql = match *t {
                    "setting" => "SELECT 0".to_string(),
                    // Only secrets of records the merge adds (an edited host
                    // has a new secret; the old one would be discarded).
                    "secret" => format!(
                        "SELECT COUNT(*) FROM bk.secret b WHERE b.id NOT IN (SELECT id FROM main.secret) AND ({})",
                        SECRET_REFS
                            .iter()
                            .map(|(table, col)| format!(
                                "EXISTS (SELECT 1 FROM bk.{table} r WHERE r.{col} = b.id AND r.id NOT IN (SELECT id FROM main.{table}))"
                            ))
                            .collect::<Vec<_>>()
                            .join(" OR ")
                    ),
                    "tag" => "SELECT COUNT(*) FROM bk.tag b WHERE NOT EXISTS (SELECT 1 FROM main.tag m WHERE m.id = b.id OR m.name = b.name COLLATE NOCASE)".to_string(),
                    _ => match key_columns(t) {
                        // `known_host` also has an id primary key.
                        Some(cols) => format!(
                            "SELECT COUNT(*) FROM bk.{t} b WHERE NOT EXISTS (SELECT 1 FROM main.{t} m WHERE {}){id}{owner}",
                            cols.iter().map(|c| format!("m.{c} = b.{c}")).collect::<Vec<_>>().join(" AND ")
                        ),
                        None => format!("SELECT COUNT(*) FROM bk.{t} b WHERE b.id NOT IN (SELECT id FROM main.{t}){owner}"),
                    },
                };
                let (new,): (i64,) = sqlx::query_as(sqlx::AssertSqlSafe(new_sql))
                    .fetch_one(&mut *conn)
                    .await?;
                tables.push(TableCount { table: (*t).to_string(), in_backup, new });
            }
            let dups: Vec<(String,)> = sqlx::query_as(
                "SELECT b.name FROM bk.host b WHERE b.id NOT IN (SELECT id FROM main.host)
                 AND EXISTS (SELECT 1 FROM main.host m WHERE m.name = b.name) ORDER BY b.name",
            )
            .fetch_all(&mut *conn)
            .await?;
            Ok::<_, CoreError>(RestorePreview {
                info,
                tables,
                duplicate_hosts: dups.into_iter().map(|(n,)| n).collect(),
            })
        }
        .await;
        detach(&mut conn).await;
        result
    }

    /// Replaces every backed-up table with the backup and stores `new_meta`
    /// (the backup's data key wrapped with the chosen master password).
    /// History tables are emptied: their rows point to replaced records.
    pub async fn restore_replace(&self, backup_db: &Path, new_meta: &VaultMeta) -> Result<()> {
        let mut conn = self.pool().acquire().await?;
        attach(&mut conn, backup_db).await?;
        let result = async {
            let mut tx = conn.begin().await?;
            sqlx::query("PRAGMA defer_foreign_keys = ON").execute(&mut *tx).await?;
            for t in EXCLUDED_TABLES.iter().filter(|t| **t != "vault_meta").chain(BACKUP_TABLES.iter().rev()) {
                sqlx::query(sqlx::AssertSqlSafe(format!("DELETE FROM main.{t}")))
                    .execute(&mut *tx)
                    .await?;
            }
            for t in BACKUP_TABLES {
                sqlx::query(sqlx::AssertSqlSafe(format!("INSERT INTO main.{t} SELECT * FROM bk.{t}")))
                    .execute(&mut *tx)
                    .await?;
            }
            let json = serde_json::to_string(new_meta)?;
            let now = now_ms();
            sqlx::query(
                "INSERT INTO main.vault_meta(id, data, created_at, updated_at) VALUES(1, ?, ?, ?)
                 ON CONFLICT(id) DO UPDATE SET data = excluded.data, updated_at = excluded.updated_at",
            )
            .bind(json)
            .bind(now)
            .bind(now)
            .execute(&mut *tx)
            .await?;
            tx.commit().await?;
            Ok::<_, CoreError>(())
        }
        .await;
        detach(&mut conn).await;
        result
    }

    /// Adds what the backup has and this database lacks; existing records are
    /// left untouched. New secrets are re-sealed from `src` (the backup's
    /// key) to `dst` (this vault). Settings are not merged.
    pub async fn restore_merge(
        &self,
        backup_db: &Path,
        src: &UnlockedVault,
        dst: &UnlockedVault,
    ) -> Result<MergeReport> {
        let mut conn = self.pool().acquire().await?;
        attach(&mut conn, backup_db).await?;
        let result = async {
            let mut tx = conn.begin().await?;
            sqlx::query("PRAGMA defer_foreign_keys = ON").execute(&mut *tx).await?;
            // Rows per table before the merge: the report is the difference
            // afterwards, so rows removed by the cleanup are not counted.
            let mut before = Vec::new();
            for t in BACKUP_TABLES.iter().filter(|t| **t != "setting") {
                let (n,): (i64,) = sqlx::query_as(sqlx::AssertSqlSafe(format!("SELECT COUNT(*) FROM main.{t}")))
                    .fetch_one(&mut *tx)
                    .await?;
                before.push((*t, n));
            }

            // Secrets: same id and kind (the AAD), new key.
            let rows: Vec<SecretRow> = sqlx::query_as(
                "SELECT id, kind, nonce, ciphertext, created_at, updated_at FROM bk.secret
                 WHERE id NOT IN (SELECT id FROM main.secret)",
            )
            .fetch_all(&mut *tx)
            .await?;
            let mut new_secrets = Vec::with_capacity(rows.len());
            for (id, kind, nonce, ciphertext, created, updated) in rows {
                let plain = src.open(&id, &kind, &Sealed { nonce, ciphertext })?;
                let sealed = dst.seal(&id, &kind, &plain)?;
                sqlx::query(
                    "INSERT INTO main.secret(id, kind, nonce, ciphertext, created_at, updated_at) VALUES(?, ?, ?, ?, ?, ?)",
                )
                .bind(&id)
                .bind(&kind)
                .bind(sealed.nonce)
                .bind(sealed.ciphertext)
                .bind(created)
                .bind(updated)
                .execute(&mut *tx)
                .await?;
                new_secrets.push(id);
            }

            // Records that exist before the merge keep their parts as they are:
            // their children are only taken from the backup for new parents.
            for parent in OWNERS.iter().map(|(_, _, p)| *p).collect::<std::collections::BTreeSet<_>>() {
                sqlx::query(sqlx::AssertSqlSafe(format!("DROP TABLE IF EXISTS temp.pre_{parent}")))
                    .execute(&mut *tx)
                    .await?;
                sqlx::query(sqlx::AssertSqlSafe(format!(
                    "CREATE TEMP TABLE pre_{parent} AS SELECT id FROM main.{parent}"
                )))
                .execute(&mut *tx)
                .await?;
            }
            for t in BACKUP_TABLES.iter().filter(|t| !matches!(**t, "secret" | "setting" | "host_tag")) {
                let filter = OWNERS
                    .iter()
                    .find(|(child, _, _)| child == t)
                    .map(|(_, col, parent)| {
                        format!(" WHERE ({col} IS NULL OR {col} NOT IN (SELECT id FROM temp.pre_{parent}))")
                    })
                    .unwrap_or_default();
                sqlx::query(sqlx::AssertSqlSafe(format!("INSERT OR IGNORE INTO main.{t} SELECT * FROM bk.{t}{filter}")))
                    .execute(&mut *tx)
                    .await?;
            }
            // Map the backup's tags to the local ones: same id first (a tag
            // renamed locally), else the same name (names are unique).
            sqlx::query(
                "INSERT OR IGNORE INTO main.host_tag(host_id, tag_id)
                 SELECT host_id, tag_id FROM (
                   SELECT ht.host_id AS host_id, COALESCE(
                     (SELECT m.id FROM main.tag m WHERE m.id = bt.id),
                     (SELECT m.id FROM main.tag m WHERE m.name = bt.name COLLATE NOCASE)
                   ) AS tag_id
                   FROM bk.host_tag ht JOIN bk.tag bt ON bt.id = ht.tag_id
                   WHERE ht.host_id NOT IN (SELECT id FROM temp.pre_host)
                 ) WHERE tag_id IS NOT NULL",
            )
            .execute(&mut *tx)
            .await?;

            // Rows whose parent was not merged (a unique conflict) are dropped.
            let mut dropped = 0i64;
            for _ in 0..16 {
                let bad: Vec<(String, i64)> = sqlx::query_as("SELECT \"table\", rowid FROM pragma_foreign_key_check WHERE rowid IS NOT NULL")
                    .fetch_all(&mut *tx)
                    .await?;
                if bad.is_empty() {
                    break;
                }
                for (table, rowid) in bad {
                    if BACKUP_TABLES.contains(&table.as_str()) {
                        dropped += sqlx::query(sqlx::AssertSqlSafe(format!("DELETE FROM main.{table} WHERE rowid = ?")))
                            .bind(rowid)
                            .execute(&mut *tx)
                            .await?
                            .rows_affected() as i64;
                    }
                }
            }
            // New secrets nobody points to (their owner was dropped).
            for id in &new_secrets {
                let mut used = false;
                for (table, col) in SECRET_REFS {
                    let (n,): (i64,) = sqlx::query_as(sqlx::AssertSqlSafe(format!(
                        "SELECT COUNT(*) FROM main.{table} WHERE {col} = ?"
                    )))
                    .bind(id)
                    .fetch_one(&mut *tx)
                    .await?;
                    if n > 0 {
                        used = true;
                        break;
                    }
                }
                if !used {
                    sqlx::query("DELETE FROM main.secret WHERE id = ?").bind(id).execute(&mut *tx).await?;
                }
            }
            let mut added = Vec::new();
            for (t, n0) in before {
                let (n,): (i64,) = sqlx::query_as(sqlx::AssertSqlSafe(format!("SELECT COUNT(*) FROM main.{t}")))
                    .fetch_one(&mut *tx)
                    .await?;
                added.push(TableCount { table: t.to_string(), in_backup: 0, new: n - n0 });
            }
            tx.commit().await?;
            Ok::<_, CoreError>(MergeReport { added, dropped })
        }
        .await;
        detach(&mut conn).await;
        result
    }

    /// Copies the database (encrypted secrets included, as they are) to `path`.
    pub async fn copy_to(&self, path: &Path) -> Result<()> {
        sqlx::query("VACUUM INTO ?")
            .bind(sql_path(path))
            .execute(self.pool())
            .await?;
        restrict(path);
        Ok(())
    }
}

/// Tables whose rows are parts of a parent record `(child, column, parent)`.
/// A merge never adds parts to a record that already existed: an edited
/// automation must not get its old steps back.
const OWNERS: &[(&str, &str, &str)] = &[
    ("automation_step", "automation_id", "automation"),
    ("monitor_channel", "monitor_id", "monitor"),
    ("port_forward", "host_id", "host"),
    ("sftp_bookmark", "host_id", "host"),
    ("zabbix_link", "host_id", "host"),
    ("host_tag", "host_id", "host"),
    ("log_favorite", "host_id", "host"),
    ("vnc_mosaic_item", "mosaic_id", "vnc_mosaic"),
];

/// `id, kind, nonce, ciphertext, created_at, updated_at` of a secret row.
type SecretRow = (String, String, Vec<u8>, Vec<u8>, i64, i64);

/// Composite primary keys of the link tables (they have no `id`).
fn key_columns(table: &str) -> Option<&'static [&'static str]> {
    match table {
        "host_tag" => Some(&["host_id", "tag_id"]),
        "monitor_channel" => Some(&["monitor_id", "channel_id"]),
        "zabbix_link" => Some(&["host_id", "zabbix_server_id"]),
        "known_host" => Some(&["host_pattern", "key_type"]),
        _ => None,
    }
}

async fn attach(conn: &mut SqliteConnection, path: &Path) -> Result<()> {
    sqlx::query("ATTACH DATABASE ? AS bk")
        .bind(sql_path(path))
        .execute(&mut *conn)
        .await?;
    Ok(())
}

async fn detach(conn: &mut SqliteConnection) {
    let _ = sqlx::query("DETACH DATABASE bk").execute(&mut *conn).await;
}

fn io(e: std::io::Error) -> CoreError {
    CoreError::Invalid(format!("io: {e}"))
}

fn invalid(msg: &str) -> CoreError {
    CoreError::BackupInvalid(msg.to_string())
}

/// Decrypts a backup file (Argon2id runs here: call it off the async runtime).
pub fn open_backup(bytes: &[u8], password: &[u8]) -> Result<OpenedBackup> {
    let rest = bytes
        .strip_prefix(MAGIC)
        .ok_or_else(|| invalid("not a Kiitos backup"))?;
    let len_bytes: [u8; 4] = rest
        .get(..4)
        .and_then(|b| b.try_into().ok())
        .ok_or_else(|| invalid("truncated"))?;
    let len = u32::from_le_bytes(len_bytes) as usize;
    if len > MAX_HEADER {
        return Err(invalid("header too large"));
    }
    let header_json = rest.get(4..4 + len).ok_or_else(|| invalid("truncated"))?;
    let ciphertext = &rest[4 + len..];
    let header: Header = serde_json::from_slice(header_json).map_err(|_| invalid("bad header"))?;
    if header.format != "kiitos-backup" {
        return Err(invalid("not a Kiitos backup"));
    }
    if header.format_version > FORMAT_VERSION || header.schema_version > latest_schema() {
        return Err(CoreError::BackupNewer);
    }
    // The file chooses the Argon2id cost: bound it before deriving anything.
    let k = header.sealed.kdf;
    if k.m_cost > MAX_KDF_MEMORY_KIB || k.t_cost > MAX_KDF_ITERATIONS || k.p_cost > MAX_KDF_LANES {
        return Err(invalid("key derivation parameters out of range"));
    }
    let aad = [MAGIC, header_json].concat();
    let sealed = PasswordSealed {
        ciphertext: ciphertext.to_vec(),
        ..header.sealed.clone()
    };
    let plain = kiitos_vault::open_with_password(password, &sealed, &aad)?;
    if plain.len() <= DEK_LEN {
        return Err(invalid("empty backup"));
    }
    let vault =
        UnlockedVault::from_dek_bytes(&plain[..DEK_LEN]).ok_or_else(|| invalid("bad key"))?;
    Ok(OpenedBackup {
        info: BackupInfo {
            created_at: header.created_at,
            app_version: header.app_version,
        },
        vault,
        schema_version: header.schema_version,
        db: Zeroizing::new(plain[DEK_LEN..].to_vec()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::secrets::kind;

    fn kdf() -> KdfParams {
        KdfParams::insecure_for_tests()
    }

    #[tokio::test]
    async fn every_table_is_classified() {
        let db = Db::memory().await.unwrap();
        let tables: Vec<(String,)> = sqlx::query_as(
            "SELECT name FROM sqlite_master WHERE type = 'table' AND name NOT LIKE 'sqlite_%' AND name != '_sqlx_migrations'",
        )
        .fetch_all(db.pool())
        .await
        .unwrap();
        for (t,) in tables {
            assert!(
                BACKUP_TABLES.contains(&t.as_str()) || EXCLUDED_TABLES.contains(&t.as_str()),
                "table {t} is neither backed up nor excluded"
            );
        }
    }

    struct TestDir(PathBuf);
    impl TestDir {
        fn new() -> Self {
            let p = std::env::temp_dir().join(format!("kiitos-backup-test-{}", new_id()));
            std::fs::create_dir_all(&p).unwrap();
            Self(p)
        }
        fn path(&self) -> &Path {
            &self.0
        }
    }
    impl Drop for TestDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    async fn file_db(dir: &Path, name: &str) -> Db {
        Db::open(&dir.join(name)).await.unwrap()
    }

    async fn seed(db: &Db, v: &UnlockedVault, host: &str, pw: &str) -> String {
        let secret = db
            .put_secret(v, kind::PASSWORD, pw.as_bytes())
            .await
            .unwrap();
        let id = new_id();
        sqlx::query(
            "INSERT INTO host(id, name, address, password_secret_id, created_at, updated_at)
             VALUES(?, ?, ?, ?, 0, 0)",
        )
        .bind(&id)
        .bind(host)
        .bind(format!("{host}.example.com"))
        .bind(&secret)
        .execute(db.pool())
        .await
        .unwrap();
        id
    }

    async fn host_password(db: &Db, v: &UnlockedVault, name: &str) -> String {
        let (sid,): (String,) =
            sqlx::query_as("SELECT password_secret_id FROM host WHERE name = ?")
                .bind(name)
                .fetch_one(db.pool())
                .await
                .unwrap();
        String::from_utf8(db.get_secret(v, &sid).await.unwrap().to_vec()).unwrap()
    }

    #[tokio::test]
    async fn backup_replace_and_merge() {
        let dir = TestDir::new();
        let a = file_db(dir.path(), "a.db").await;
        let va = a.create_vault(b"master-a", kdf()).await.unwrap();
        seed(&a, &va, "web-01", "pw-web").await;
        sqlx::query("INSERT INTO automation(id, name, created_at, updated_at) VALUES('auto-1', 'deploy', 0, 0)")
            .execute(a.pool())
            .await
            .unwrap();
        sqlx::query("INSERT INTO automation_step(id, automation_id, position, kind) VALUES('step-old', 'auto-1', 0, 'command')")
            .execute(a.pool())
            .await
            .unwrap();
        a.set_setting(
            "app",
            &serde_json::json!({"theme": "dark", "remember_on_device": true, "agent_path": "/x"}),
        )
        .await
        .unwrap();
        let bytes = a
            .create_backup(&va, b"backup-password", kdf(), "test", dir.path())
            .await
            .unwrap();
        assert!(bytes.starts_with(MAGIC));
        // No temporary snapshot left behind.
        let leftovers: Vec<_> = std::fs::read_dir(dir.path())
            .unwrap()
            .filter_map(|e| e.ok())
            .filter(|e| {
                e.file_name()
                    .to_string_lossy()
                    .starts_with(".kiitos-backup-")
            })
            .collect();
        assert!(leftovers.is_empty());

        assert!(matches!(
            open_backup(&bytes, b"wrong"),
            Err(CoreError::Vault(_))
        ));
        let mut tampered = bytes.clone();
        let i = MAGIC.len() + 10;
        tampered[i] ^= 1;
        assert!(open_backup(&tampered, b"backup-password").is_err());
        assert!(matches!(
            open_backup(b"nope", b"x"),
            Err(CoreError::BackupInvalid(_))
        ));

        let opened = open_backup(&bytes, b"backup-password").unwrap();
        let restored_path = dir.path().join("restored.db");
        write_private(&restored_path, &opened.db).unwrap();
        let restored = Db::open(&restored_path).await.unwrap();
        let app: serde_json::Value = restored.setting("app").await.unwrap().unwrap();
        assert_eq!(
            app,
            serde_json::json!({"theme": "dark"}),
            "device settings stay out"
        );
        restored.pool().close().await;

        // Editing an automation recreates its steps; merging the older
        // backup back must not bring the old ones in again.
        sqlx::query("DELETE FROM automation_step")
            .execute(a.pool())
            .await
            .unwrap();
        sqlx::query("INSERT INTO automation_step(id, automation_id, position, kind) VALUES('step-new', 'auto-1', 0, 'command')")
            .execute(a.pool())
            .await
            .unwrap();
        a.restore_merge(&restored_path, &opened.vault, &va)
            .await
            .unwrap();
        let steps: Vec<(String,)> = sqlx::query_as("SELECT id FROM automation_step")
            .fetch_all(a.pool())
            .await
            .unwrap();
        assert_eq!(steps, vec![("step-new".to_string(),)]);

        // Merge into another vault with its own data.
        let b = file_db(dir.path(), "b.db").await;
        let vb = b.create_vault(b"master-b", kdf()).await.unwrap();
        seed(&b, &vb, "db-01", "pw-db").await;
        let preview = b
            .restore_preview(&restored_path, opened.info.clone())
            .await
            .unwrap();
        let hosts = preview.tables.iter().find(|t| t.table == "host").unwrap();
        assert_eq!((hosts.in_backup, hosts.new), (1, 1));
        let report = b
            .restore_merge(&restored_path, &opened.vault, &vb)
            .await
            .unwrap();
        assert_eq!(report.dropped, 0);
        assert_eq!(host_password(&b, &vb, "web-01").await, "pw-web");
        assert_eq!(host_password(&b, &vb, "db-01").await, "pw-db");
        // Merging again adds nothing.
        let again = b
            .restore_merge(&restored_path, &opened.vault, &vb)
            .await
            .unwrap();
        assert!(again.added.iter().all(|t| t.new == 0), "{again:?}");

        // Replace: the vault now holds exactly the backup, unlocked by master-b.
        let meta = opened.vault.rewrap(b"master-b", kdf()).unwrap();
        b.restore_replace(&restored_path, &meta).await.unwrap();
        let vb2 = b.unlock_vault(b"master-b").await.unwrap();
        assert_eq!(host_password(&b, &vb2, "web-01").await, "pw-web");
        let (n,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM host")
            .fetch_one(b.pool())
            .await
            .unwrap();
        assert_eq!(n, 1);
        let (fk,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM pragma_foreign_key_check")
            .fetch_one(b.pool())
            .await
            .unwrap();
        assert_eq!(fk, 0);
    }
}
