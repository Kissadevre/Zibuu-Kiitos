//! SFTP for Kiitos: a file-system abstraction over the local disk and remote
//! SFTP sessions, plus a transfer queue (local↔remote and remote↔remote).

pub mod endpoint;
pub mod queue;

pub use endpoint::{Endpoint, Entry, EntryKind};
pub use queue::{ConflictPolicy, TransferEvent, TransferQueue, TransferRequest, TransferState};

#[derive(Debug, thiserror::Error)]
pub enum SftpError {
    #[error("sftp: {0}")]
    Sftp(#[from] russh_sftp::client::error::Error),
    #[error("ssh: {0}")]
    Ssh(#[from] kiitos_ssh::SshError),
    #[error("io: {0}")]
    Io(#[from] std::io::Error),
    #[error("cancelled")]
    Cancelled,
    #[error("{0}")]
    Other(String),
}

impl SftpError {
    pub fn code(&self) -> &'static str {
        match self {
            SftpError::Sftp(_) => "sftp",
            SftpError::Ssh(e) => e.code(),
            SftpError::Io(_) => "io",
            SftpError::Cancelled => "cancelled",
            SftpError::Other(_) => "sftp",
        }
    }
}

pub type Result<T> = std::result::Result<T, SftpError>;

/// Opens an SFTP session on an SSH connection.
pub async fn open_session(
    conn: &kiitos_ssh::SshConnection,
) -> Result<russh_sftp::client::SftpSession> {
    let channel = conn.open_subsystem("sftp").await?;
    Ok(russh_sftp::client::SftpSession::new(channel.into_stream()).await?)
}
