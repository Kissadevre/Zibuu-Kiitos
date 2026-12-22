//! SSH key generation, parsing and export.

use russh::keys::ssh_key::{self, LineEnding, PrivateKey, rand_core::UnwrapErr};
use russh::keys::{Algorithm, EcdsaCurve, HashAlg};
use serde::{Deserialize, Serialize};
use ts_rs::TS;
use zeroize::Zeroizing;

use crate::{Result, SshError};

/// Key types Kiitos can generate.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "kebab-case")]
#[ts(export)]
pub enum KeyAlgorithm {
    Ed25519,
    Rsa3072,
    Rsa4096,
    EcdsaP256,
    EcdsaP384,
}

/// Public information about a parsed key.
#[derive(Debug, Clone, Serialize, TS)]
#[ts(export)]
pub struct KeyInfo {
    pub algorithm: String,
    pub bits: Option<u32>,
    pub fingerprint_sha256: String,
    pub public_key: String,
    pub comment: String,
    pub encrypted: bool,
}

/// A parsed private key, re-encoded as unencrypted OpenSSH for storage in the vault.
pub struct ParsedKey {
    pub info: KeyInfo,
    pub openssh_private: Zeroizing<String>,
}

fn bits_of(key: &PrivateKey) -> Option<u32> {
    match key.key_data() {
        ssh_key::private::KeypairData::Rsa(k) => Some(k.key_size()),
        ssh_key::private::KeypairData::Ecdsa(k) => Some(match k.curve() {
            EcdsaCurve::NistP256 => 256,
            EcdsaCurve::NistP384 => 384,
            EcdsaCurve::NistP521 => 521,
        }),
        ssh_key::private::KeypairData::Ed25519(_) => Some(256),
        _ => None,
    }
}

fn info(key: &PrivateKey, encrypted: bool) -> KeyInfo {
    let public = key.public_key();
    KeyInfo {
        algorithm: key.algorithm().as_str().to_string(),
        bits: bits_of(key),
        fingerprint_sha256: public.fingerprint(HashAlg::Sha256).to_string(),
        public_key: public.to_openssh().unwrap_or_default(),
        comment: key.comment().to_string(),
        encrypted,
    }
}

fn encode(key: &PrivateKey) -> Result<Zeroizing<String>> {
    key.to_openssh(LineEnding::LF)
        .map(|s| Zeroizing::new(s.to_string()))
        .map_err(|e| SshError::Other(e.to_string()))
}

/// Generates a new key.
pub fn generate(alg: KeyAlgorithm, comment: &str) -> Result<ParsedKey> {
    let mut rng = UnwrapErr(getrandom::SysRng);
    let mut key = match alg {
        KeyAlgorithm::Ed25519 => PrivateKey::random(&mut rng, Algorithm::Ed25519),
        KeyAlgorithm::EcdsaP256 => PrivateKey::random(
            &mut rng,
            Algorithm::Ecdsa {
                curve: EcdsaCurve::NistP256,
            },
        ),
        KeyAlgorithm::EcdsaP384 => PrivateKey::random(
            &mut rng,
            Algorithm::Ecdsa {
                curve: EcdsaCurve::NistP384,
            },
        ),
        KeyAlgorithm::Rsa3072 | KeyAlgorithm::Rsa4096 => {
            let bits = if alg == KeyAlgorithm::Rsa3072 {
                3072
            } else {
                4096
            };
            let kp = ssh_key::private::RsaKeypair::random(&mut rng, bits)
                .map_err(|e| SshError::Other(e.to_string()))?;
            Ok(PrivateKey::from(kp))
        }
    }
    .map_err(|e| SshError::Other(e.to_string()))?;
    key.set_comment(comment);
    Ok(ParsedKey {
        info: info(&key, false),
        openssh_private: encode(&key)?,
    })
}

/// True if the text is an encrypted private key that needs a passphrase.
pub fn needs_passphrase(text: &str) -> bool {
    matches!(
        russh::keys::decode_secret_key(text, None),
        Err(russh::keys::Error::KeyIsEncrypted)
    ) || text.contains("ENCRYPTED")
        || text.contains("Encryption: aes")
}

/// Parses OpenSSH, PEM (PKCS#1/PKCS#8) or PuTTY keys, decrypting with `passphrase`.
pub fn parse_private(text: &str, passphrase: Option<&str>) -> Result<ParsedKey> {
    let encrypted = needs_passphrase(text);
    let key = russh::keys::decode_secret_key(text.trim(), passphrase)?;
    Ok(ParsedKey {
        info: info(&key, encrypted),
        openssh_private: encode(&key)?,
    })
}

/// Exports a stored key as OpenSSH, optionally protected with a new passphrase.
pub fn export_private(openssh: &str, passphrase: Option<&str>) -> Result<Zeroizing<String>> {
    let key = russh::keys::decode_secret_key(openssh, None)?;
    match passphrase.filter(|p| !p.is_empty()) {
        None => encode(&key),
        Some(p) => {
            let enc = key
                .encrypt(&mut UnwrapErr(getrandom::SysRng), p)
                .map_err(|e| SshError::Other(e.to_string()))?;
            encode(&enc)
        }
    }
}

/// Parses a public key line (`ssh-ed25519 AAAA... comment`).
pub fn parse_public(line: &str) -> Result<KeyInfo> {
    let pk = ssh_key::PublicKey::from_openssh(line.trim())
        .map_err(|e| SshError::Other(e.to_string()))?;
    Ok(KeyInfo {
        algorithm: pk.algorithm().as_str().to_string(),
        bits: None,
        fingerprint_sha256: pk.fingerprint(HashAlg::Sha256).to_string(),
        public_key: pk.to_openssh().unwrap_or_default(),
        comment: pk.comment().to_string(),
        encrypted: false,
    })
}

/// Shell snippet that appends `public_key` to authorized_keys if absent.
pub fn deploy_command(public_key: &str) -> String {
    let key = public_key.trim().replace('\'', "");
    format!(
        "umask 077; mkdir -p ~/.ssh && touch ~/.ssh/authorized_keys && chmod 700 ~/.ssh && chmod 600 ~/.ssh/authorized_keys && (grep -qxF '{key}' ~/.ssh/authorized_keys || printf '%s\\n' '{key}' >> ~/.ssh/authorized_keys) && echo KIITOS_DEPLOYED"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generate_parse_export_roundtrip() {
        for alg in [
            KeyAlgorithm::Ed25519,
            KeyAlgorithm::EcdsaP256,
            KeyAlgorithm::EcdsaP384,
        ] {
            let k = generate(alg, "test@kiitos").unwrap();
            assert!(k.info.fingerprint_sha256.starts_with("SHA256:"));
            let parsed = parse_private(&k.openssh_private, None).unwrap();
            assert_eq!(parsed.info.fingerprint_sha256, k.info.fingerprint_sha256);
            let enc = export_private(&k.openssh_private, Some("pass")).unwrap();
            assert!(needs_passphrase(&enc));
            assert!(parse_private(&enc, None).is_err());
            let back = parse_private(&enc, Some("pass")).unwrap();
            assert_eq!(back.info.fingerprint_sha256, k.info.fingerprint_sha256);
            assert!(back.info.encrypted);
            let pubinfo = parse_public(&k.info.public_key).unwrap();
            assert_eq!(pubinfo.fingerprint_sha256, k.info.fingerprint_sha256);
        }
    }

    #[test]
    fn rsa_generation_reports_bits() {
        let k = generate(KeyAlgorithm::Rsa3072, "rsa").unwrap();
        assert_eq!(k.info.bits, Some(3072));
        assert_eq!(k.info.algorithm, "ssh-rsa");
    }

    #[test]
    fn deploy_command_is_idempotent_shape() {
        let c = deploy_command("ssh-ed25519 AAAA test");
        assert!(c.contains("grep -qxF 'ssh-ed25519 AAAA test'"));
    }
}
