//! SSH client for Kiitos, built on `russh`.
//!
//! - Connection chains (jump hosts) over `direct-tcpip` channels.
//! - Password, private key and system agent authentication.
//! - Host key verification delegated to the caller (trust on first use).
//! - Interactive shells with PTY, command execution, port forwarding and
//!   agent forwarding.

mod agent;
mod client;
pub mod forward;
pub mod keys;
pub mod shell;

pub use agent::{AgentKey, list_agent_keys};
pub use client::{
    AuthCredential, ConnectTarget, ExecOutput, HostKeyInfo, HostKeyVerifier, SshConnection,
    connect_chain,
};
pub use russh;

/// Errors from the SSH layer.
#[derive(Debug, thiserror::Error)]
pub enum SshError {
    #[error("ssh: {0}")]
    Russh(#[from] russh::Error),
    #[error("key: {0}")]
    Key(#[from] russh::keys::Error),
    #[error("io: {0}")]
    Io(#[from] std::io::Error),
    #[error("authentication failed for {0}")]
    AuthFailed(String),
    #[error("host key rejected for {0}")]
    HostKeyRejected(String),
    #[error("agent unavailable: {0}")]
    AgentUnavailable(String),
    #[error("connection timed out")]
    Timeout,
    #[error("channel closed")]
    Closed,
    #[error("{0}")]
    Other(String),
}

impl SshError {
    pub fn code(&self) -> &'static str {
        match self {
            SshError::AuthFailed(_) => "ssh_auth_failed",
            SshError::HostKeyRejected(_) => "ssh_host_key_rejected",
            SshError::AgentUnavailable(_) => "ssh_agent_unavailable",
            SshError::Timeout => "ssh_timeout",
            SshError::Key(_) => "ssh_key",
            SshError::Io(_) => "ssh_io",
            SshError::Closed => "ssh_closed",
            SshError::Russh(_) | SshError::Other(_) => "ssh",
        }
    }
}

pub type Result<T> = std::result::Result<T, SshError>;
