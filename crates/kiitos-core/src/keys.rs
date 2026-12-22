//! SSH keys stored in the vault (metadata here, private part in `secret`).

use kiitos_vault::UnlockedVault;
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use ts_rs::TS;
use zeroize::Zeroizing;

use crate::secrets::kind;
use crate::{CoreError, Db, Result, new_id, now_ms};

#[derive(Debug, Clone, Serialize, Deserialize, FromRow, TS)]
#[ts(export)]
pub struct SshKey {
    pub id: String,
    pub name: String,
    pub algorithm: String,
    pub bits: Option<i64>,
    pub comment: String,
    pub fingerprint_sha256: String,
    pub public_key: String,
    pub has_passphrase: bool,
    pub created_at: i64,
    /// Hosts and identities using this key.
    #[sqlx(skip)]
    pub used_by: Vec<String>,
}

/// Data to store a new key (already parsed by the SSH layer).
pub struct NewKey<'a> {
    pub name: &'a str,
    pub algorithm: &'a str,
    pub bits: Option<u32>,
    pub comment: &'a str,
    pub fingerprint_sha256: &'a str,
    pub public_key: &'a str,
    /// Unencrypted OpenSSH private key; sealed in the vault.
    pub private_openssh: &'a str,
    /// Original passphrase, kept only if the user asked for it.
    pub passphrase: Option<&'a str>,
}

const COLS: &str = "id, name, algorithm, bits, comment, fingerprint_sha256, public_key, has_passphrase, created_at";

impl Db {
    pub async fn list_keys(&self) -> Result<Vec<SshKey>> {
        let mut keys = sqlx::query_as::<_, SshKey>(sqlx::AssertSqlSafe(format!(
            "SELECT {COLS} FROM ssh_key ORDER BY name COLLATE NOCASE"
        )))
        .fetch_all(self.pool())
        .await?;
        let usage: Vec<(String, String)> = sqlx::query_as(
            "SELECT key_id, name FROM host WHERE key_id IS NOT NULL
             UNION ALL SELECT key_id, 'identidad ' || name FROM identity WHERE key_id IS NOT NULL",
        )
        .fetch_all(self.pool())
        .await?;
        for k in &mut keys {
            k.used_by = usage
                .iter()
                .filter(|(id, _)| id == &k.id)
                .map(|(_, n)| n.clone())
                .collect();
        }
        Ok(keys)
    }

    pub async fn get_key(&self, id: &str) -> Result<SshKey> {
        sqlx::query_as::<_, SshKey>(sqlx::AssertSqlSafe(format!(
            "SELECT {COLS} FROM ssh_key WHERE id = ?"
        )))
        .bind(id)
        .fetch_optional(self.pool())
        .await?
        .ok_or_else(|| CoreError::NotFound(format!("key {id}")))
    }

    /// `(id, name, fingerprint)` of every key (for exports).
    pub async fn key_refs(&self) -> Result<Vec<(String, String, String)>> {
        Ok(
            sqlx::query_as("SELECT id, name, fingerprint_sha256 FROM ssh_key")
                .fetch_all(self.pool())
                .await?,
        )
    }

    pub async fn find_key_by_fingerprint(&self, fp: &str) -> Result<Option<SshKey>> {
        Ok(sqlx::query_as::<_, SshKey>(sqlx::AssertSqlSafe(format!(
            "SELECT {COLS} FROM ssh_key WHERE fingerprint_sha256 = ?"
        )))
        .bind(fp)
        .fetch_optional(self.pool())
        .await?)
    }

    pub async fn add_key(&self, vault: &UnlockedVault, k: NewKey<'_>) -> Result<SshKey> {
        if k.name.trim().is_empty() {
            return Err(CoreError::Invalid("name is required".into()));
        }
        if self
            .find_key_by_fingerprint(k.fingerprint_sha256)
            .await?
            .is_some()
        {
            return Err(CoreError::Invalid("key already in vault".into()));
        }
        let private_id = self
            .put_secret(vault, kind::PRIVATE_KEY, k.private_openssh.as_bytes())
            .await?;
        let pass_id = match k.passphrase.filter(|p| !p.is_empty()) {
            Some(p) => Some(
                self.put_secret(vault, kind::PASSPHRASE, p.as_bytes())
                    .await?,
            ),
            None => None,
        };
        let id = new_id();
        let now = now_ms();
        sqlx::query(
            "INSERT INTO ssh_key(id, name, algorithm, bits, comment, fingerprint_sha256, public_key, private_secret_id,
             has_passphrase, passphrase_secret_id, created_at, updated_at) VALUES(?,?,?,?,?,?,?,?,?,?,?,?)",
        )
        .bind(&id)
        .bind(k.name.trim())
        .bind(k.algorithm)
        .bind(k.bits.map(i64::from))
        .bind(k.comment)
        .bind(k.fingerprint_sha256)
        .bind(k.public_key)
        .bind(&private_id)
        .bind(pass_id.is_some())
        .bind(&pass_id)
        .bind(now)
        .bind(now)
        .execute(self.pool())
        .await?;
        self.get_key(&id).await
    }

    pub async fn rename_key(&self, id: &str, name: &str) -> Result<SshKey> {
        if name.trim().is_empty() {
            return Err(CoreError::Invalid("name is required".into()));
        }
        sqlx::query("UPDATE ssh_key SET name = ?, updated_at = ? WHERE id = ?")
            .bind(name.trim())
            .bind(now_ms())
            .bind(id)
            .execute(self.pool())
            .await?;
        self.get_key(id).await
    }

    /// Unencrypted OpenSSH private key from the vault.
    pub async fn key_private(&self, vault: &UnlockedVault, id: &str) -> Result<Zeroizing<String>> {
        let (sid,): (String,) =
            sqlx::query_as("SELECT private_secret_id FROM ssh_key WHERE id = ?")
                .bind(id)
                .fetch_optional(self.pool())
                .await?
                .ok_or_else(|| CoreError::NotFound(format!("key {id}")))?;
        let bytes = self.get_secret(vault, &sid).await?;
        String::from_utf8(bytes.to_vec())
            .map(Zeroizing::new)
            .map_err(|_| CoreError::Invalid("key is not utf-8".into()))
    }

    pub async fn delete_key(&self, id: &str) -> Result<()> {
        let row: Option<(String, Option<String>)> = sqlx::query_as(
            "SELECT private_secret_id, passphrase_secret_id FROM ssh_key WHERE id = ?",
        )
        .bind(id)
        .fetch_optional(self.pool())
        .await?;
        let (private, pass) = row.ok_or_else(|| CoreError::NotFound(format!("key {id}")))?;
        sqlx::query("DELETE FROM ssh_key WHERE id = ?")
            .bind(id)
            .execute(self.pool())
            .await?;
        self.delete_secret(&private).await?;
        if let Some(p) = pass {
            self.delete_secret(&p).await?;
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
    async fn key_lifecycle_and_usage() {
        let db = Db::memory().await.unwrap();
        let v = db
            .create_vault(b"pw", KdfParams::insecure_for_tests())
            .await
            .unwrap();
        let k = db
            .add_key(
                &v,
                NewKey {
                    name: "Prod",
                    algorithm: "ssh-ed25519",
                    bits: Some(256),
                    comment: "c",
                    fingerprint_sha256: "SHA256:x",
                    public_key: "ssh-ed25519 AAAA c",
                    private_openssh: "PRIVATE",
                    passphrase: None,
                },
            )
            .await
            .unwrap();
        assert_eq!(db.key_private(&v, &k.id).await.unwrap().as_str(), "PRIVATE");
        let dup = NewKey {
            name: "Dup",
            algorithm: "ssh-ed25519",
            bits: None,
            comment: "",
            fingerprint_sha256: "SHA256:x",
            public_key: "",
            private_openssh: "",
            passphrase: None,
        };
        assert!(db.add_key(&v, dup).await.is_err());
        db.save_host(
            &v,
            None,
            HostInput {
                name: "web".into(),
                address: "a".into(),
                key_id: Some(k.id.clone()),
                ..Default::default()
            },
        )
        .await
        .unwrap();
        assert_eq!(
            db.list_keys().await.unwrap()[0].used_by,
            vec!["web".to_string()]
        );
        db.delete_key(&k.id).await.unwrap();
        assert!(db.list_keys().await.unwrap().is_empty());
    }
}
