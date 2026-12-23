use serde::Serialize;
use ts_rs::TS;

/// Errors from the core layer. Serialized to the interface as a code plus
/// parameters; the text shown to the user comes from vue-i18n.
#[derive(Debug, thiserror::Error)]
pub enum CoreError {
    #[error("database error: {0}")]
    Db(#[from] sqlx::Error),
    #[error("migration error: {0}")]
    Migrate(#[from] sqlx::migrate::MigrateError),
    #[error("vault error: {0}")]
    Vault(#[from] kiitos_vault::VaultError),
    #[error("json error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("not found: {0}")]
    NotFound(String),
    #[error("vault is locked")]
    Locked,
    #[error("vault is not initialized")]
    VaultMissing,
    #[error("vault already exists")]
    VaultExists,
    #[error("invalid input: {0}")]
    Invalid(String),
    #[error("invalid backup: {0}")]
    BackupInvalid(String),
    #[error("the backup comes from a newer Kiitos")]
    BackupNewer,
}

pub type Result<T> = std::result::Result<T, CoreError>;

/// Error payload sent to the interface.
#[derive(Debug, Clone, Serialize, TS)]
#[ts(export)]
pub struct ErrorPayload {
    pub code: String,
    pub detail: String,
}

impl CoreError {
    pub fn code(&self) -> &'static str {
        match self {
            CoreError::Db(_) => "db",
            CoreError::Migrate(_) => "migrate",
            CoreError::Vault(kiitos_vault::VaultError::WrongPassword) => "wrong_password",
            CoreError::Vault(_) => "vault",
            CoreError::Json(_) => "json",
            CoreError::NotFound(_) => "not_found",
            CoreError::Locked => "locked",
            CoreError::VaultMissing => "vault_missing",
            CoreError::VaultExists => "vault_exists",
            CoreError::Invalid(_) => "invalid",
            CoreError::BackupInvalid(_) => "backup_invalid",
            CoreError::BackupNewer => "backup_newer",
        }
    }

    pub fn payload(&self) -> ErrorPayload {
        ErrorPayload {
            code: self.code().to_string(),
            detail: self.to_string(),
        }
    }
}
