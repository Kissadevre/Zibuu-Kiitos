//! Import and export: Kiitos JSON, `~/.ssh/config`, CSV and `known_hosts`.
//! Exports never contain secrets (see docs/modulos/importar-exportar.md).

pub mod csv_import;
pub mod export;
pub mod known_hosts;
pub mod ssh_config;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Debug, thiserror::Error)]
pub enum PortableError {
    #[error("core: {0}")]
    Core(#[from] kiitos_core::CoreError),
    #[error("json: {0}")]
    Json(#[from] serde_json::Error),
    #[error("csv: {0}")]
    Csv(#[from] csv::Error),
    #[error("unsupported file: {0}")]
    Unsupported(String),
}

pub type Result<T> = std::result::Result<T, PortableError>;

/// How to resolve an item that already exists.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum ConflictStrategy {
    Skip,
    Replace,
    Duplicate,
}

/// Summary of an import (preview or applied).
#[derive(Debug, Clone, Default, Serialize, TS)]
#[ts(export)]
pub struct ImportReport {
    pub created: Vec<String>,
    pub updated: Vec<String>,
    pub skipped: Vec<String>,
    pub conflicts: Vec<String>,
    pub warnings: Vec<String>,
    /// Hosts that still need a password or a key after the import.
    pub needs_secret: Vec<String>,
}
