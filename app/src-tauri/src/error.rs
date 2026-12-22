//! Errors returned to the interface as `{ code, detail }`.

use kiitos_core::CoreError;
use kiitos_core::error::ErrorPayload;
use serde::Serialize;

#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error(transparent)]
    Core(#[from] CoreError),
    #[error(transparent)]
    Ssh(#[from] kiitos_ssh::SshError),
    #[error(transparent)]
    Portable(#[from] kiitos_portable::PortableError),
    #[error("local terminal: {0}")]
    Local(#[from] kiitos_term_local::LocalTermError),
    #[error("io: {0}")]
    Io(#[from] std::io::Error),
    #[error("{1}")]
    Coded(&'static str, String),
}

impl AppError {
    pub fn coded(code: &'static str, detail: impl Into<String>) -> Self {
        AppError::Coded(code, detail.into())
    }

    fn payload(&self) -> ErrorPayload {
        match self {
            AppError::Core(e) => e.payload(),
            AppError::Ssh(e) => ErrorPayload {
                code: e.code().into(),
                detail: e.to_string(),
            },
            AppError::Portable(kiitos_portable::PortableError::Core(e)) => e.payload(),
            AppError::Portable(e) => ErrorPayload {
                code: "import".into(),
                detail: e.to_string(),
            },
            AppError::Local(e) => ErrorPayload {
                code: "local_terminal".into(),
                detail: e.to_string(),
            },
            AppError::Io(e) => ErrorPayload {
                code: "io".into(),
                detail: e.to_string(),
            },
            AppError::Coded(c, d) => ErrorPayload {
                code: (*c).into(),
                detail: d.clone(),
            },
        }
    }
}

impl Serialize for AppError {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        self.payload().serialize(s)
    }
}

pub type AppResult<T> = Result<T, AppError>;
