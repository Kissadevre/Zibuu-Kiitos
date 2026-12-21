use std::collections::HashMap;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::time::Duration;

use russh::client::{self, Handle, Msg, Session};
use russh::keys::{HashAlg, PrivateKeyWithHashAlg, PublicKeyOrCertificate};
use russh::{Channel, ChannelMsg, Disconnect};
use serde::Serialize;
use tokio::sync::Mutex;
use ts_rs::TS;
use zeroize::Zeroizing;

use crate::agent::{connect_agent, identity_info};
use crate::{Result, SshError};

/// Upper bound for the SSH handshake, including the host-key prompt.
const HANDSHAKE_LIMIT: Duration = Duration::from_secs(330);

/// Information about a host key presented by a server.
#[derive(Debug, Clone, Serialize, TS)]
#[ts(export)]
pub struct HostKeyInfo {
    pub host: String,
    pub port: u16,
    pub key_type: String,
    pub fingerprint_sha256: String,
    pub public_key: String,
}

type VerifyFuture = Pin<Box<dyn Future<Output = bool> + Send>>;

/// Decides whether a host key is trusted. The app checks its database and,
/// for unknown or changed keys, asks the user.
pub type HostKeyVerifier = Arc<dyn Fn(HostKeyInfo) -> VerifyFuture + Send + Sync>;

/// Credentials for one hop.
pub enum AuthCredential {
    Password(Zeroizing<String>),
    Key {
        private_key: Zeroizing<String>,
        passphrase: Option<Zeroizing<String>>,
    },
    Agent {
        path: Option<String>,
    },
}

/// One hop of a connection chain.
pub struct ConnectTarget {
    pub label: String,
    pub address: String,
    pub port: u16,
    pub username: String,
    pub auth: AuthCredential,
    pub keepalive_secs: Option<u32>,
    pub agent_forwarding: bool,
    pub agent_path: Option<String>,
    pub connect_timeout: Duration,
}

/// Where remote (`-R`) forwards deliver incoming connections.
pub(crate) type RemoteTargets =
    Arc<Mutex<HashMap<(String, u32), (String, u16, tokio::sync::watch::Receiver<bool>)>>>;

pub(crate) struct Handler {
    host: String,
    port: u16,
    verifier: HostKeyVerifier,
    remote_targets: RemoteTargets,
    agent_forwarding: bool,
    agent_path: Option<String>,
}

impl client::Handler for Handler {
    type Error = SshError;

    async fn check_server_key(
        &mut self,
        key: &PublicKeyOrCertificate,
    ) -> std::result::Result<bool, Self::Error> {
        let pk = key.public_key();
        let info = HostKeyInfo {
            host: self.host.clone(),
            port: self.port,
            key_type: pk.algorithm().as_str().to_string(),
            fingerprint_sha256: pk.fingerprint(HashAlg::Sha256).to_string(),
            public_key: pk.to_openssh().unwrap_or_default(),
        };
        Ok((self.verifier)(info).await)
    }

    async fn server_channel_open_forwarded_tcpip(
        &mut self,
        channel: Channel<Msg>,
        connected_address: &str,
        connected_port: u32,
        _originator_address: &str,
        _originator_port: u32,
        reply: client::ChannelOpenHandle,
        _session: &mut Session,
    ) -> std::result::Result<(), Self::Error> {
        // Servers may report the bind address differently; fall back to the port.
        let target = {
            let map = self.remote_targets.lock().await;
            map.get(&(connected_address.to_string(), connected_port))
                .cloned()
                .or_else(|| {
                    map.iter()
                        .find(|((_, p), _)| *p == connected_port)
                        .map(|(_, t)| t.clone())
                })
        };
        reply.accept().await;
        if let Some((host, port, stop)) = target {
            tokio::spawn(async move {
                if let Ok(mut tcp) = tokio::net::TcpStream::connect((host.as_str(), port)).await {
                    let mut stream = channel.into_stream();
                    tokio::select! {
                        _ = tokio::io::copy_bidirectional(&mut tcp, &mut stream) => {}
                        () = crate::forward::stopped(stop) => {}
                    }
                }
            });
        }
        Ok(())
    }

    async fn server_channel_open_agent_forward(
        &mut self,
        channel: Channel<Msg>,
        reply: client::ChannelOpenHandle,
        _session: &mut Session,
    ) -> std::result::Result<(), Self::Error> {
        if !self.agent_forwarding {
            return Ok(());
        }
        reply.accept().await;
        let path = self.agent_path.clone();
        tokio::spawn(async move {
            if let Err(e) = pipe_agent(channel, path).await {
                tracing::warn!("agent forwarding failed: {e}");
            }
        });
        Ok(())
    }
}

async fn pipe_agent(channel: Channel<Msg>, path: Option<String>) -> Result<()> {
    let mut stream = channel.into_stream();
    #[cfg(unix)]
    {
        let p = match path {
            Some(p) => p,
            None => std::env::var("SSH_AUTH_SOCK")
                .map_err(|_| SshError::AgentUnavailable("SSH_AUTH_SOCK".into()))?,
        };
        let mut sock = tokio::net::UnixStream::connect(p).await?;
        tokio::io::copy_bidirectional(&mut sock, &mut stream).await?;
    }
    #[cfg(windows)]
    {
        use tokio::net::windows::named_pipe::ClientOptions;
        let pipe = path.unwrap_or_else(|| r"\\.\pipe\openssh-ssh-agent".to_string());
        let mut sock = ClientOptions::new().open(&pipe)?;
        tokio::io::copy_bidirectional(&mut sock, &mut stream).await?;
    }
    Ok(())
}

/// Sends SIGTERM and closes the channel when a running command is abandoned.
struct KillOnDrop {
    write: Option<Arc<russh::ChannelWriteHalf<Msg>>>,
}

impl Drop for KillOnDrop {
    fn drop(&mut self) {
        if let Some(w) = self.write.take()
            && let Ok(rt) = tokio::runtime::Handle::try_current()
        {
            rt.spawn(async move {
                let _ = w.signal(russh::Sig::TERM).await;
                let _ = w.eof().await;
                let _ = w.close().await;
            });
        }
    }
}

/// Result of running a command.
#[derive(Debug, Clone, Default, Serialize, TS)]
#[ts(export)]
pub struct ExecOutput {
    pub exit_code: Option<u32>,
    pub stdout: String,
    pub stderr: String,
}

/// An authenticated SSH connection (possibly through jump hosts).
pub struct SshConnection {
    pub(crate) handle: Handle<Handler>,
    pub(crate) remote_targets: RemoteTargets,
    pub(crate) agent_forwarding: bool,
    /// Keeps jump host connections alive for as long as this one lives.
    _jumps: Vec<Arc<SshConnection>>,
    pub label: String,
}

impl std::fmt::Debug for SshConnection {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "SshConnection({})", self.label)
    }
}

fn config(keepalive: Option<u32>) -> Arc<client::Config> {
    Arc::new(client::Config {
        keepalive_interval: keepalive
            .filter(|k| *k > 0)
            .map(|k| Duration::from_secs(u64::from(k))),
        keepalive_max: 3,
        nodelay: true,
        ..Default::default()
    })
}

async fn authenticate(handle: &mut Handle<Handler>, target: &ConnectTarget) -> Result<()> {
    let user = target.username.clone();
    let ok = match &target.auth {
        AuthCredential::Password(pw) => handle
            .authenticate_password(user, pw.as_str())
            .await?
            .success(),
        AuthCredential::Key {
            private_key,
            passphrase,
        } => {
            let key = russh::keys::decode_secret_key(
                private_key,
                passphrase.as_ref().map(|p| p.as_str()),
            )?;
            let hash = handle.best_supported_rsa_hash().await?.flatten();
            handle
                .authenticate_publickey(user, PrivateKeyWithHashAlg::new(Arc::new(key), hash))
                .await?
                .success()
        }
        AuthCredential::Agent { path } => {
            let mut agent = connect_agent(path.as_deref().or(target.agent_path.as_deref())).await?;
            let ids = agent
                .request_identities()
                .await
                .map_err(|e| SshError::AgentUnavailable(e.to_string()))?;
            let hash = handle.best_supported_rsa_hash().await?.flatten();
            let mut ok = false;
            for id in &ids {
                let (key, _) = identity_info(id);
                match handle
                    .authenticate_publickey_with(user.clone(), key, hash, &mut agent)
                    .await
                {
                    Ok(r) if r.success() => {
                        ok = true;
                        break;
                    }
                    Ok(_) => continue,
                    Err(e) => tracing::debug!("agent key rejected: {e}"),
                }
            }
            ok
        }
    };
    if ok {
        Ok(())
    } else {
        Err(SshError::AuthFailed(target.label.clone()))
    }
}

async fn finish(
    mut handle: Handle<Handler>,
    target: &ConnectTarget,
    remote_targets: RemoteTargets,
    jumps: Vec<Arc<SshConnection>>,
) -> Result<SshConnection> {
    authenticate(&mut handle, target).await?;
    Ok(SshConnection {
        handle,
        remote_targets,
        agent_forwarding: target.agent_forwarding,
        _jumps: jumps,
        label: target.label.clone(),
    })
}

fn handler(target: &ConnectTarget, verifier: &HostKeyVerifier, rt: &RemoteTargets) -> Handler {
    Handler {
        host: target.address.clone(),
        port: target.port,
        verifier: verifier.clone(),
        remote_targets: rt.clone(),
        agent_forwarding: target.agent_forwarding,
        agent_path: target.agent_path.clone(),
    }
}

/// Connects through a chain of hops; the last one is the destination.
pub async fn connect_chain(
    chain: Vec<ConnectTarget>,
    verifier: HostKeyVerifier,
) -> Result<SshConnection> {
    let mut prev: Option<Arc<SshConnection>> = None;
    let mut jumps: Vec<Arc<SshConnection>> = Vec::new();
    let total = chain.len();
    for (i, target) in chain.into_iter().enumerate() {
        let rt: RemoteTargets = Arc::default();
        let h = handler(&target, &verifier, &rt);
        let cfg = config(target.keepalive_secs);
        // The timeout covers only reaching the server: the handshake waits for
        // host-key verification, which may involve the user reading a prompt.
        let handle = match &prev {
            None => {
                let tcp = tokio::time::timeout(
                    target.connect_timeout,
                    tokio::net::TcpStream::connect((target.address.as_str(), target.port)),
                )
                .await
                .map_err(|_| SshError::Timeout)??;
                let _ = tcp.set_nodelay(true);
                tokio::time::timeout(HANDSHAKE_LIMIT, client::connect_stream(cfg, tcp, h))
                    .await
                    .map_err(|_| SshError::Timeout)??
            }
            Some(p) => {
                let ch = tokio::time::timeout(
                    target.connect_timeout,
                    p.handle.channel_open_direct_tcpip(
                        target.address.clone(),
                        u32::from(target.port),
                        "127.0.0.1",
                        0,
                    ),
                )
                .await
                .map_err(|_| SshError::Timeout)??;
                tokio::time::timeout(
                    HANDSHAKE_LIMIT,
                    client::connect_stream(cfg, ch.into_stream(), h),
                )
                .await
                .map_err(|_| SshError::Timeout)??
            }
        };
        let conn = Arc::new(finish(handle, &target, rt, jumps.clone()).await?);
        if i + 1 < total {
            jumps.push(conn.clone());
        }
        prev = Some(conn);
    }
    let last = prev.ok_or_else(|| SshError::Other("empty chain".into()))?;
    Arc::try_unwrap(last).map_err(|_| SshError::Other("connection still shared".into()))
}

impl SshConnection {
    pub fn is_closed(&self) -> bool {
        self.handle.is_closed()
    }

    pub(crate) async fn session_channel(&self) -> Result<Channel<Msg>> {
        Ok(self.handle.channel_open_session().await?)
    }

    /// Runs a command and collects its output (capped at `max_bytes` per stream).
    /// If the future is dropped (timeout), the remote command is terminated.
    pub async fn exec(&self, command: &str, max_bytes: usize) -> Result<ExecOutput> {
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let code = self
            .exec_streaming(command, None, |data, is_err| {
                let buf = if is_err { &mut err } else { &mut out };
                if buf.len() < max_bytes {
                    buf.extend_from_slice(&data[..data.len().min(max_bytes - buf.len())]);
                }
            })
            .await?;
        Ok(ExecOutput {
            exit_code: code,
            stdout: String::from_utf8_lossy(&out).into_owned(),
            stderr: String::from_utf8_lossy(&err).into_owned(),
        })
    }

    /// Runs a command streaming each chunk of output to `on_output`.
    pub async fn exec_streaming<F>(
        &self,
        command: &str,
        stdin: Option<Vec<u8>>,
        mut on_output: F,
    ) -> Result<Option<u32>>
    where
        F: FnMut(&[u8], bool) + Send,
    {
        let ch = self.session_channel().await?;
        ch.exec(true, command).await?;
        let (mut read, write) = ch.split();
        let write = Arc::new(write);
        // If this future is dropped (cancelled run), stop the remote command.
        let mut guard = KillOnDrop {
            write: Some(write.clone()),
        };
        // Input is sent while output is read, so neither side can stall.
        // Without input the command still gets EOF, so `cat` and friends end.
        let feeder = {
            let w = write.clone();
            Some(tokio::spawn(async move {
                if let Some(input) = stdin {
                    let _ = w.data(&input[..]).await;
                }
                let _ = w.eof().await;
            }))
        };
        let mut code = None;
        while let Some(msg) = read.wait().await {
            match msg {
                ChannelMsg::Data { data } => on_output(&data, false),
                ChannelMsg::ExtendedData { data, .. } => on_output(&data, true),
                ChannelMsg::ExitStatus { exit_status } => code = Some(exit_status),
                _ => {}
            }
        }
        guard.write = None;
        if let Some(f) = feeder {
            f.abort();
        }
        Ok(code)
    }

    /// Opens a raw `direct-tcpip` channel (used by local/dynamic forwards).
    pub async fn open_tcpip(&self, host: &str, port: u16) -> Result<Channel<Msg>> {
        Ok(self
            .handle
            .channel_open_direct_tcpip(host.to_string(), u32::from(port), "127.0.0.1", 0)
            .await?)
    }

    /// Opens an SFTP subsystem channel.
    pub async fn open_subsystem(&self, name: &str) -> Result<Channel<Msg>> {
        let ch = self.session_channel().await?;
        ch.request_subsystem(true, name).await?;
        Ok(ch)
    }

    pub async fn disconnect(&self) {
        let _ = self
            .handle
            .disconnect(Disconnect::ByApplication, "", "en")
            .await;
    }
}
