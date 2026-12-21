//! Access to the system SSH agent (OpenSSH agent, Pageant, password managers).

use russh::keys::HashAlg;
use russh::keys::agent::AgentIdentity;
use russh::keys::agent::client::AgentClient;
use serde::Serialize;
use ts_rs::TS;

use crate::{Result, SshError};

/// A key offered by the system agent.
#[derive(Debug, Clone, Serialize, TS)]
#[ts(export)]
pub struct AgentKey {
    pub algorithm: String,
    pub fingerprint_sha256: String,
    pub comment: String,
    pub public_key: String,
}

pub(crate) type BoxedAgent =
    AgentClient<Box<dyn russh::keys::agent::client::AgentStream + Send + Unpin + 'static>>;

/// Optional override of the agent location (Settings), else the platform default.
pub(crate) async fn connect_agent(path: Option<&str>) -> Result<BoxedAgent> {
    #[cfg(unix)]
    {
        let path = match path {
            Some(p) => p.to_string(),
            None => std::env::var("SSH_AUTH_SOCK")
                .map_err(|_| SshError::AgentUnavailable("SSH_AUTH_SOCK is not set".into()))?,
        };
        let stream = tokio::net::UnixStream::connect(&path)
            .await
            .map_err(|e| SshError::AgentUnavailable(format!("{path}: {e}")))?;
        Ok(AgentClient::connect(stream).dynamic())
    }
    #[cfg(windows)]
    {
        use tokio::net::windows::named_pipe::ClientOptions;
        let pipe = path.unwrap_or(r"\\.\pipe\openssh-ssh-agent").to_string();
        match ClientOptions::new().open(&pipe) {
            Ok(stream) => Ok(AgentClient::connect(stream).dynamic()),
            Err(_) => {
                let client = AgentClient::connect_pageant()
                    .await
                    .map_err(|e| SshError::AgentUnavailable(format!("pageant: {e}")))?;
                Ok(client.dynamic())
            }
        }
    }
}

pub(crate) fn identity_info(id: &AgentIdentity) -> (russh::keys::PublicKey, String) {
    match id {
        AgentIdentity::PublicKey { key, comment } => (key.clone(), comment.clone()),
        AgentIdentity::Certificate {
            certificate,
            comment,
        } => (
            russh::keys::PublicKey::from(certificate.public_key().clone()),
            comment.clone(),
        ),
    }
}

/// Lists the keys the system agent offers.
pub async fn list_agent_keys(path: Option<&str>) -> Result<Vec<AgentKey>> {
    let mut agent = connect_agent(path).await?;
    let ids = agent
        .request_identities()
        .await
        .map_err(|e| SshError::AgentUnavailable(e.to_string()))?;
    Ok(ids
        .iter()
        .map(|id| {
            let (key, comment) = identity_info(id);
            AgentKey {
                algorithm: key.algorithm().as_str().to_string(),
                fingerprint_sha256: key.fingerprint(HashAlg::Sha256).to_string(),
                comment,
                public_key: key.to_openssh().unwrap_or_default(),
            }
        })
        .collect())
}
