//! Vault metadata and encrypted secrets persisted in SQLite.

use kiitos_vault::{KdfParams, Sealed, UnlockedVault, VaultMeta};
use zeroize::Zeroizing;

use crate::{CoreError, Db, Result, new_id, now_ms};

/// Kinds of secrets (bound into the AEAD associated data).
pub mod kind {
    pub const PASSWORD: &str = "password";
    pub const PRIVATE_KEY: &str = "private_key";
    pub const PASSPHRASE: &str = "passphrase";
    pub const API_TOKEN: &str = "api_token";
    pub const CHANNEL: &str = "channel";
    pub const MONITOR: &str = "monitor";
}

impl Db {
    pub async fn vault_meta(&self) -> Result<Option<VaultMeta>> {
        let row: Option<(String,)> = sqlx::query_as("SELECT data FROM vault_meta WHERE id = 1")
            .fetch_optional(self.pool())
            .await?;
        row.map(|(d,)| serde_json::from_str(&d).map_err(Into::into))
            .transpose()
    }

    async fn store_meta(&self, meta: &VaultMeta, insert: bool) -> Result<()> {
        let json = serde_json::to_string(meta)?;
        let now = now_ms();
        if insert {
            sqlx::query(
                "INSERT INTO vault_meta(id, data, created_at, updated_at) VALUES(1, ?, ?, ?)",
            )
            .bind(json)
            .bind(now)
            .bind(now)
            .execute(self.pool())
            .await?;
        } else {
            sqlx::query("UPDATE vault_meta SET data = ?, updated_at = ? WHERE id = 1")
                .bind(json)
                .bind(now)
                .execute(self.pool())
                .await?;
        }
        Ok(())
    }

    /// Creates the vault. Fails if one exists.
    pub async fn create_vault(&self, password: &[u8], kdf: KdfParams) -> Result<UnlockedVault> {
        if self.vault_meta().await?.is_some() {
            return Err(CoreError::VaultExists);
        }
        let pw = password.to_vec();
        let (meta, vault) =
            tokio::task::spawn_blocking(move || UnlockedVault::create(&Zeroizing::new(pw), kdf))
                .await
                .map_err(|e| CoreError::Invalid(e.to_string()))??;
        self.store_meta(&meta, true).await?;
        Ok(vault)
    }

    /// Unlocks the vault with the master password (Argon2 runs off the async runtime).
    pub async fn unlock_vault(&self, password: &[u8]) -> Result<UnlockedVault> {
        let meta = self.vault_meta().await?.ok_or(CoreError::VaultMissing)?;
        let pw = Zeroizing::new(password.to_vec());
        tokio::task::spawn_blocking(move || UnlockedVault::unlock(&meta, &pw))
            .await
            .map_err(|e| CoreError::Invalid(e.to_string()))?
            .map_err(Into::into)
    }

    /// Changes the master password, keeping every secret readable.
    pub async fn change_master_password(
        &self,
        vault: &UnlockedVault,
        current: &[u8],
        new: &[u8],
    ) -> Result<()> {
        let meta = self.vault_meta().await?.ok_or(CoreError::VaultMissing)?;
        let (cur, kdf) = (Zeroizing::new(current.to_vec()), meta.kdf);
        let ok = tokio::task::spawn_blocking(move || UnlockedVault::verify_password(&meta, &cur))
            .await
            .map_err(|e| CoreError::Invalid(e.to_string()))?;
        if !ok {
            return Err(CoreError::Vault(kiitos_vault::VaultError::WrongPassword));
        }
        let new_meta = vault.rewrap(new, kdf)?;
        self.store_meta(&new_meta, false).await
    }

    /// Stores a new secret and returns its id.
    pub async fn put_secret(
        &self,
        vault: &UnlockedVault,
        kind: &str,
        value: &[u8],
    ) -> Result<String> {
        let id = new_id();
        let sealed = vault.seal(&id, kind, value)?;
        let now = now_ms();
        sqlx::query(
            "INSERT INTO secret(id, kind, nonce, ciphertext, created_at, updated_at) VALUES(?, ?, ?, ?, ?, ?)",
        )
        .bind(&id)
        .bind(kind)
        .bind(sealed.nonce)
        .bind(sealed.ciphertext)
        .bind(now)
        .bind(now)
        .execute(self.pool())
        .await?;
        Ok(id)
    }

    /// Replaces the value of an existing secret.
    pub async fn update_secret(&self, vault: &UnlockedVault, id: &str, value: &[u8]) -> Result<()> {
        let (kind,): (String,) = sqlx::query_as("SELECT kind FROM secret WHERE id = ?")
            .bind(id)
            .fetch_optional(self.pool())
            .await?
            .ok_or_else(|| CoreError::NotFound(format!("secret {id}")))?;
        let sealed = vault.seal(id, &kind, value)?;
        sqlx::query("UPDATE secret SET nonce = ?, ciphertext = ?, updated_at = ? WHERE id = ?")
            .bind(sealed.nonce)
            .bind(sealed.ciphertext)
            .bind(now_ms())
            .bind(id)
            .execute(self.pool())
            .await?;
        Ok(())
    }

    /// Stores or replaces: returns the (possibly new) secret id.
    pub async fn upsert_secret(
        &self,
        vault: &UnlockedVault,
        existing: Option<&str>,
        kind: &str,
        value: &[u8],
    ) -> Result<String> {
        match existing {
            Some(id) => {
                self.update_secret(vault, id, value).await?;
                Ok(id.to_string())
            }
            None => self.put_secret(vault, kind, value).await,
        }
    }

    /// Decrypts a secret.
    pub async fn get_secret(&self, vault: &UnlockedVault, id: &str) -> Result<Zeroizing<Vec<u8>>> {
        let row: Option<(String, Vec<u8>, Vec<u8>)> =
            sqlx::query_as("SELECT kind, nonce, ciphertext FROM secret WHERE id = ?")
                .bind(id)
                .fetch_optional(self.pool())
                .await?;
        let (kind, nonce, ciphertext) =
            row.ok_or_else(|| CoreError::NotFound(format!("secret {id}")))?;
        Ok(vault.open(id, &kind, &Sealed { nonce, ciphertext })?)
    }

    /// Any stored secret id (to validate a remembered key).
    pub async fn any_secret_id(&self) -> Result<Option<String>> {
        let row: Option<(String,)> = sqlx::query_as("SELECT id FROM secret LIMIT 1")
            .fetch_optional(self.pool())
            .await?;
        Ok(row.map(|(id,)| id))
    }

    pub async fn delete_secret(&self, id: &str) -> Result<()> {
        sqlx::query("DELETE FROM secret WHERE id = ?")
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
    async fn vault_lifecycle_and_secrets() {
        let db = Db::memory().await.unwrap();
        assert!(db.vault_meta().await.unwrap().is_none());
        let kdf = KdfParams::insecure_for_tests();
        let v = db.create_vault(b"pw", kdf).await.unwrap();
        assert!(matches!(
            db.create_vault(b"pw", kdf).await,
            Err(CoreError::VaultExists)
        ));
        let id = db.put_secret(&v, kind::PASSWORD, b"s3cret").await.unwrap();
        assert_eq!(db.get_secret(&v, &id).await.unwrap().as_slice(), b"s3cret");
        db.update_secret(&v, &id, b"other").await.unwrap();

        assert!(db.unlock_vault(b"bad").await.is_err());
        let v2 = db.unlock_vault(b"pw").await.unwrap();
        assert_eq!(db.get_secret(&v2, &id).await.unwrap().as_slice(), b"other");

        db.change_master_password(&v2, b"pw", b"pw2").await.unwrap();
        assert!(db.unlock_vault(b"pw").await.is_err());
        let v3 = db.unlock_vault(b"pw2").await.unwrap();
        assert_eq!(db.get_secret(&v3, &id).await.unwrap().as_slice(), b"other");
        assert!(
            db.change_master_password(&v3, b"wrong", b"x")
                .await
                .is_err()
        );

        db.delete_secret(&id).await.unwrap();
        assert!(db.get_secret(&v3, &id).await.is_err());
    }
}
