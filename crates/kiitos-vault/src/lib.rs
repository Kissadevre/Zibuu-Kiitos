//! Vault cryptography for Kiitos.
//!
//! A master password is stretched with Argon2id into a key-encryption key
//! (KEK). The KEK wraps a random data-encryption key (DEK). Every secret is
//! sealed with the DEK using XChaCha20-Poly1305, binding its id and kind as
//! associated data. See `docs/SEGURIDAD.md`.
//!
//! This crate is storage-agnostic: it produces and consumes plain values that
//! the caller persists.

use argon2::{Algorithm, Argon2, Params, Version};
use chacha20poly1305::aead::{Aead, Payload};
use chacha20poly1305::{KeyInit, XChaCha20Poly1305, XNonce};
pub use secrecy;
use secrecy::{ExposeSecret, SecretBox, SecretSlice};
use serde::{Deserialize, Serialize};
use zeroize::{Zeroize, Zeroizing};

const KEY_LEN: usize = 32;
const SALT_LEN: usize = 16;
const NONCE_LEN: usize = 24;
const DEK_AAD: &[u8] = b"kiitos:dek:v1";

/// Errors produced by the vault.
#[derive(Debug, thiserror::Error)]
pub enum VaultError {
    #[error("wrong master password")]
    WrongPassword,
    #[error("secret could not be decrypted (corrupted or tampered)")]
    Corrupted,
    #[error("invalid key derivation parameters")]
    InvalidParams,
    #[error("operating system random generator failed")]
    Random,
    #[error("encryption failed")]
    Encrypt,
}

pub type Result<T> = std::result::Result<T, VaultError>;

/// Argon2id parameters stored with the vault so they can be raised later.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct KdfParams {
    /// Memory in KiB.
    pub m_cost: u32,
    pub t_cost: u32,
    pub p_cost: u32,
}

impl Default for KdfParams {
    /// 64 MiB, 3 iterations, 1 lane.
    fn default() -> Self {
        Self {
            m_cost: 64 * 1024,
            t_cost: 3,
            p_cost: 1,
        }
    }
}

impl KdfParams {
    /// Cheap parameters for tests only.
    #[doc(hidden)]
    pub fn insecure_for_tests() -> Self {
        Self {
            m_cost: 8,
            t_cost: 1,
            p_cost: 1,
        }
    }
}

/// Everything needed to unlock the vault, safe to store unencrypted.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VaultMeta {
    pub version: u32,
    pub kdf: KdfParams,
    pub salt: Vec<u8>,
    pub dek_nonce: Vec<u8>,
    pub wrapped_dek: Vec<u8>,
}

/// A sealed secret: nonce + ciphertext (with tag).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Sealed {
    pub nonce: Vec<u8>,
    pub ciphertext: Vec<u8>,
}

/// The unlocked vault. Holds the DEK in memory until dropped.
pub struct UnlockedVault {
    dek: SecretBox<[u8; KEY_LEN]>,
}

impl std::fmt::Debug for UnlockedVault {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("UnlockedVault(..)")
    }
}

fn random<const N: usize>() -> Result<[u8; N]> {
    let mut buf = [0u8; N];
    getrandom::fill(&mut buf).map_err(|_| VaultError::Random)?;
    Ok(buf)
}

fn derive_kek(password: &[u8], salt: &[u8], kdf: KdfParams) -> Result<Zeroizing<[u8; KEY_LEN]>> {
    let params = Params::new(kdf.m_cost, kdf.t_cost, kdf.p_cost, Some(KEY_LEN))
        .map_err(|_| VaultError::InvalidParams)?;
    let argon = Argon2::new(Algorithm::Argon2id, Version::V0x13, params);
    let mut out = Zeroizing::new([0u8; KEY_LEN]);
    argon
        .hash_password_into(password, salt, out.as_mut())
        .map_err(|_| VaultError::InvalidParams)?;
    Ok(out)
}

fn cipher(key: &[u8; KEY_LEN]) -> XChaCha20Poly1305 {
    // Length is fixed at compile time, so this cannot fail.
    XChaCha20Poly1305::new_from_slice(key).expect("32-byte key")
}

fn nonce_from(bytes: &[u8]) -> Result<XNonce> {
    XNonce::try_from(bytes).map_err(|_| VaultError::Corrupted)
}

fn wrap_dek(dek: &[u8; KEY_LEN], password: &[u8], kdf: KdfParams) -> Result<VaultMeta> {
    let salt: [u8; SALT_LEN] = random()?;
    let nonce: [u8; NONCE_LEN] = random()?;
    let kek = derive_kek(password, &salt, kdf)?;
    let wrapped = cipher(&kek)
        .encrypt(
            &XNonce::from(nonce),
            Payload {
                msg: dek,
                aad: DEK_AAD,
            },
        )
        .map_err(|_| VaultError::Encrypt)?;
    Ok(VaultMeta {
        version: 1,
        kdf,
        salt: salt.to_vec(),
        dek_nonce: nonce.to_vec(),
        wrapped_dek: wrapped,
    })
}

fn secret_aad(id: &str, kind: &str) -> Vec<u8> {
    format!("kiitos:secret:v1:{kind}:{id}").into_bytes()
}

impl UnlockedVault {
    /// Creates a new vault protected by `password`.
    pub fn create(password: &[u8], kdf: KdfParams) -> Result<(VaultMeta, Self)> {
        let mut dek: [u8; KEY_LEN] = random()?;
        let meta = wrap_dek(&dek, password, kdf)?;
        let vault = Self {
            dek: SecretBox::new(Box::new(dek)),
        };
        dek.zeroize();
        Ok((meta, vault))
    }

    /// Unlocks an existing vault.
    pub fn unlock(meta: &VaultMeta, password: &[u8]) -> Result<Self> {
        let kek = derive_kek(password, &meta.salt, meta.kdf)?;
        let nonce = nonce_from(&meta.dek_nonce)?;
        let plain = Zeroizing::new(
            cipher(&kek)
                .decrypt(
                    &nonce,
                    Payload {
                        msg: &meta.wrapped_dek,
                        aad: DEK_AAD,
                    },
                )
                .map_err(|_| VaultError::WrongPassword)?,
        );
        Self::from_dek_bytes(&plain).ok_or(VaultError::Corrupted)
    }

    /// Rebuilds the vault from a DEK remembered in the OS keyring.
    pub fn from_dek_bytes(bytes: &[u8]) -> Option<Self> {
        let arr: [u8; KEY_LEN] = bytes.try_into().ok()?;
        Some(Self {
            dek: SecretBox::new(Box::new(arr)),
        })
    }

    /// Raw DEK, only to store it in the OS keyring when the user asks for it.
    pub fn export_dek(&self) -> SecretSlice<u8> {
        SecretSlice::from(self.dek.expose_secret().to_vec())
    }

    /// Wraps the same DEK with a new password (password change).
    pub fn rewrap(&self, new_password: &[u8], kdf: KdfParams) -> Result<VaultMeta> {
        wrap_dek(self.dek.expose_secret(), new_password, kdf)
    }

    /// Checks a password against stored metadata without replacing the vault.
    pub fn verify_password(meta: &VaultMeta, password: &[u8]) -> bool {
        Self::unlock(meta, password).is_ok()
    }

    /// Encrypts a secret bound to `id` and `kind`.
    pub fn seal(&self, id: &str, kind: &str, plaintext: &[u8]) -> Result<Sealed> {
        let nonce: [u8; NONCE_LEN] = random()?;
        let aad = secret_aad(id, kind);
        let ciphertext = cipher(self.dek.expose_secret())
            .encrypt(
                &XNonce::from(nonce),
                Payload {
                    msg: plaintext,
                    aad: &aad,
                },
            )
            .map_err(|_| VaultError::Encrypt)?;
        Ok(Sealed {
            nonce: nonce.to_vec(),
            ciphertext,
        })
    }

    /// Decrypts a secret; fails if `id` or `kind` do not match.
    pub fn open(&self, id: &str, kind: &str, sealed: &Sealed) -> Result<Zeroizing<Vec<u8>>> {
        let nonce = nonce_from(&sealed.nonce)?;
        let aad = secret_aad(id, kind);
        cipher(self.dek.expose_secret())
            .decrypt(
                &nonce,
                Payload {
                    msg: &sealed.ciphertext,
                    aad: &aad,
                },
            )
            .map(Zeroizing::new)
            .map_err(|_| VaultError::Corrupted)
    }
}

/// Data encrypted with a key derived from a password (vault backups).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PasswordSealed {
    pub kdf: KdfParams,
    pub salt: Vec<u8>,
    pub nonce: Vec<u8>,
    #[serde(skip)]
    pub ciphertext: Vec<u8>,
}

/// Fresh salt and nonce for [`seal_with_params`] (the ciphertext is empty).
/// Callers that bind the parameters into the associated data pick them first.
pub fn password_params(kdf: KdfParams) -> Result<PasswordSealed> {
    let salt: [u8; SALT_LEN] = random()?;
    let nonce: [u8; NONCE_LEN] = random()?;
    Ok(PasswordSealed {
        kdf,
        salt: salt.to_vec(),
        nonce: nonce.to_vec(),
        ciphertext: Vec::new(),
    })
}

/// Encrypts `plaintext` with a key stretched from `password` (Argon2id) and
/// the salt and nonce in `params`, binding `aad`. Use each `params` once.
pub fn seal_with_params(
    password: &[u8],
    params: &PasswordSealed,
    aad: &[u8],
    plaintext: &[u8],
) -> Result<Vec<u8>> {
    if params.salt.len() != SALT_LEN {
        return Err(VaultError::InvalidParams);
    }
    let key = derive_kek(password, &params.salt, params.kdf)?;
    let nonce = nonce_from(&params.nonce)?;
    cipher(&key)
        .encrypt(
            &nonce,
            Payload {
                msg: plaintext,
                aad,
            },
        )
        .map_err(|_| VaultError::Encrypt)
}

/// Encrypts `plaintext` with fresh parameters (see [`seal_with_params`]).
pub fn seal_with_password(
    password: &[u8],
    kdf: KdfParams,
    aad: &[u8],
    plaintext: &[u8],
) -> Result<PasswordSealed> {
    let mut sealed = password_params(kdf)?;
    sealed.ciphertext = seal_with_params(password, &sealed, aad, plaintext)?;
    Ok(sealed)
}

/// Decrypts data sealed by [`seal_with_password`]. A wrong password and a
/// tampered `aad` or ciphertext are indistinguishable: both give
/// [`VaultError::WrongPassword`].
pub fn open_with_password(
    password: &[u8],
    sealed: &PasswordSealed,
    aad: &[u8],
) -> Result<Zeroizing<Vec<u8>>> {
    if sealed.salt.len() != SALT_LEN {
        return Err(VaultError::Corrupted);
    }
    let key = derive_kek(password, &sealed.salt, sealed.kdf)?;
    let nonce = nonce_from(&sealed.nonce)?;
    cipher(&key)
        .decrypt(
            &nonce,
            Payload {
                msg: &sealed.ciphertext,
                aad,
            },
        )
        .map(Zeroizing::new)
        .map_err(|_| VaultError::WrongPassword)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kdf() -> KdfParams {
        KdfParams::insecure_for_tests()
    }

    #[test]
    fn password_sealed_roundtrip_and_tamper() {
        let sealed = seal_with_password(b"backup pw", kdf(), b"header", b"payload").unwrap();
        let open = open_with_password(b"backup pw", &sealed, b"header").unwrap();
        assert_eq!(open.as_slice(), b"payload");
        assert!(matches!(
            open_with_password(b"other", &sealed, b"header"),
            Err(VaultError::WrongPassword)
        ));
        assert!(open_with_password(b"backup pw", &sealed, b"header2").is_err());
        let mut bad = sealed.clone();
        bad.ciphertext[0] ^= 1;
        assert!(open_with_password(b"backup pw", &bad, b"header").is_err());
    }

    #[test]
    fn create_unlock_roundtrip() {
        let (meta, v) = UnlockedVault::create(b"correct horse", kdf()).unwrap();
        let sealed = v.seal("id1", "password", b"hunter2").unwrap();
        let v2 = UnlockedVault::unlock(&meta, b"correct horse").unwrap();
        assert_eq!(
            v2.open("id1", "password", &sealed).unwrap().as_slice(),
            b"hunter2"
        );
    }

    #[test]
    fn wrong_password_is_rejected() {
        let (meta, _) = UnlockedVault::create(b"a", kdf()).unwrap();
        assert!(matches!(
            UnlockedVault::unlock(&meta, b"b"),
            Err(VaultError::WrongPassword)
        ));
        assert!(!UnlockedVault::verify_password(&meta, b"b"));
    }

    #[test]
    fn aad_binds_id_and_kind() {
        let (_, v) = UnlockedVault::create(b"a", kdf()).unwrap();
        let sealed = v.seal("id1", "password", b"x").unwrap();
        assert!(v.open("id2", "password", &sealed).is_err());
        assert!(v.open("id1", "private_key", &sealed).is_err());
    }

    #[test]
    fn tampering_is_detected() {
        let (_, v) = UnlockedVault::create(b"a", kdf()).unwrap();
        let mut sealed = v.seal("id", "k", b"secret").unwrap();
        sealed.ciphertext[0] ^= 1;
        assert!(v.open("id", "k", &sealed).is_err());
    }

    #[test]
    fn rewrap_keeps_secrets_readable() {
        let (_, v) = UnlockedVault::create(b"old", kdf()).unwrap();
        let sealed = v.seal("id", "k", b"data").unwrap();
        let meta2 = v.rewrap(b"new", kdf()).unwrap();
        assert!(UnlockedVault::unlock(&meta2, b"old").is_err());
        let v2 = UnlockedVault::unlock(&meta2, b"new").unwrap();
        assert_eq!(v2.open("id", "k", &sealed).unwrap().as_slice(), b"data");
    }

    #[test]
    fn dek_export_restores_vault() {
        let (_, v) = UnlockedVault::create(b"a", kdf()).unwrap();
        let sealed = v.seal("id", "k", b"data").unwrap();
        let dek = v.export_dek();
        let v2 = UnlockedVault::from_dek_bytes(dek.expose_secret()).unwrap();
        assert_eq!(v2.open("id", "k", &sealed).unwrap().as_slice(), b"data");
    }

    #[test]
    fn default_params_are_strong() {
        let p = KdfParams::default();
        assert!(p.m_cost >= 64 * 1024 && p.t_cost >= 3);
    }
}
