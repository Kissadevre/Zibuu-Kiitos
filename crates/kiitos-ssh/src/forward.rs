//! Port forwarding: local (-L), remote (-R) and dynamic SOCKS5 (-D).

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::watch;
use tokio::task::JoinHandle;

use crate::client::SshConnection;
use crate::{Result, SshError};

/// Traffic counters of a running forward.
#[derive(Debug, Default)]
pub struct ForwardStats {
    pub connections: AtomicU64,
    pub bytes_in: AtomicU64,
    pub bytes_out: AtomicU64,
}

/// A running forward; dropping it does not stop it, call `stop`.
pub struct RunningForward {
    task: Option<JoinHandle<()>>,
    /// Closes every connection carried by this forward when set.
    stop: watch::Sender<bool>,
    conn: Arc<SshConnection>,
    pub stats: Arc<ForwardStats>,
    remote: Option<(Arc<SshConnection>, String, u32)>,
}

impl RunningForward {
    /// True when the SSH connection carrying this forward has closed.
    pub fn is_dead(&self) -> bool {
        self.conn.is_closed()
    }

    pub async fn stop(mut self) {
        let _ = self.stop.send(true);
        if let Some(t) = self.task.take() {
            t.abort();
        }
        if let Some((conn, addr, port)) = self.remote.take() {
            conn.remote_targets
                .lock()
                .await
                .remove(&(addr.clone(), port));
            let _ = conn.handle.cancel_tcpip_forward(addr, port).await;
        }
    }
}

/// Resolves when the forward is stopped (or its owner is gone).
pub(crate) async fn stopped(mut rx: watch::Receiver<bool>) {
    while !*rx.borrow() {
        if rx.changed().await.is_err() {
            return;
        }
    }
}

async fn pipe(
    conn: Arc<SshConnection>,
    mut sock: TcpStream,
    host: String,
    port: u16,
    stats: Arc<ForwardStats>,
    stop: watch::Receiver<bool>,
) {
    stats.connections.fetch_add(1, Ordering::Relaxed);
    let Ok(ch) = conn.open_tcpip(&host, port).await else {
        return;
    };
    let mut stream = ch.into_stream();
    tokio::select! {
        r = tokio::io::copy_bidirectional(&mut sock, &mut stream) => {
            if let Ok((a, b)) = r {
                stats.bytes_out.fetch_add(a, Ordering::Relaxed);
                stats.bytes_in.fetch_add(b, Ordering::Relaxed);
            }
        }
        () = stopped(stop) => {}
    }
}

/// SOCKS: answer success only once the SSH channel to the target is open.
async fn socks_pipe(
    conn: Arc<SshConnection>,
    mut sock: TcpStream,
    host: String,
    port: u16,
    stats: Arc<ForwardStats>,
    stop: watch::Receiver<bool>,
) {
    stats.connections.fetch_add(1, Ordering::Relaxed);
    let ch = match conn.open_tcpip(&host, port).await {
        Ok(ch) => ch,
        Err(_) => {
            // 0x05: connection refused.
            let _ = sock.write_all(&[5, 5, 0, 1, 0, 0, 0, 0, 0, 0]).await;
            return;
        }
    };
    if sock
        .write_all(&[5, 0, 0, 1, 0, 0, 0, 0, 0, 0])
        .await
        .is_err()
    {
        return;
    }
    let mut stream = ch.into_stream();
    tokio::select! {
        r = tokio::io::copy_bidirectional(&mut sock, &mut stream) => {
            if let Ok((a, b)) = r {
                stats.bytes_out.fetch_add(a, Ordering::Relaxed);
                stats.bytes_in.fetch_add(b, Ordering::Relaxed);
            }
        }
        () = stopped(stop) => {}
    }
}

/// `-L bind:port:target_host:target_port`
pub async fn start_local(
    conn: Arc<SshConnection>,
    bind: &str,
    port: u16,
    target_host: String,
    target_port: u16,
) -> Result<RunningForward> {
    let listener = TcpListener::bind((bind, port)).await?;
    let conn_ref = conn.clone();
    let stats = Arc::new(ForwardStats::default());
    let (stop, stop_rx) = watch::channel(false);
    let s = stats.clone();
    let task = tokio::spawn(async move {
        while let Ok((sock, _)) = listener.accept().await {
            tokio::spawn(pipe(
                conn.clone(),
                sock,
                target_host.clone(),
                target_port,
                s.clone(),
                stop_rx.clone(),
            ));
        }
    });
    Ok(RunningForward {
        task: Some(task),
        stop,
        conn: conn_ref,
        stats,
        remote: None,
    })
}

/// `-D bind:port` (SOCKS5, CONNECT only, no authentication).
pub async fn start_dynamic(
    conn: Arc<SshConnection>,
    bind: &str,
    port: u16,
) -> Result<RunningForward> {
    let listener = TcpListener::bind((bind, port)).await?;
    let conn_ref = conn.clone();
    let stats = Arc::new(ForwardStats::default());
    let (stop, stop_rx) = watch::channel(false);
    let s = stats.clone();
    let task = tokio::spawn(async move {
        while let Ok((sock, _)) = listener.accept().await {
            let (conn, s, rx) = (conn.clone(), s.clone(), stop_rx.clone());
            tokio::spawn(async move {
                if let Ok((sock, host, port)) = socks5_handshake(sock).await {
                    socks_pipe(conn, sock, host, port, s, rx).await;
                }
            });
        }
    });
    Ok(RunningForward {
        task: Some(task),
        stop,
        conn: conn_ref,
        stats,
        remote: None,
    })
}

/// `-R bind:port:target_host:target_port`
pub async fn start_remote(
    conn: Arc<SshConnection>,
    bind: &str,
    port: u16,
    target_host: String,
    target_port: u16,
) -> Result<RunningForward> {
    let (stop, stop_rx) = watch::channel(false);
    let key = (bind.to_string(), u32::from(port));
    {
        let mut map = conn.remote_targets.lock().await;
        if map.contains_key(&key) {
            return Err(SshError::Other(kiitos_i18n::t!(
                "tunnel.duplicate",
                address = format!("{bind}:{port}")
            )));
        }
        map.insert(key.clone(), (target_host, target_port, stop_rx));
    }
    let bound = match conn
        .handle
        .tcpip_forward(bind.to_string(), u32::from(port))
        .await
    {
        Ok(b) => b,
        Err(e) => {
            conn.remote_targets.lock().await.remove(&key);
            return Err(e.into());
        }
    };
    let port = if port == 0 { bound } else { u32::from(port) };
    Ok(RunningForward {
        task: None,
        stop,
        conn: conn.clone(),
        stats: Arc::new(ForwardStats::default()),
        remote: Some((conn, bind.to_string(), port)),
    })
}

/// Minimal SOCKS5 server side: no-auth, CONNECT, IPv4/IPv6/domain.
pub(crate) async fn socks5_handshake(mut s: TcpStream) -> Result<(TcpStream, String, u16)> {
    let mut head = [0u8; 2];
    s.read_exact(&mut head).await?;
    if head[0] != 5 {
        return Err(SshError::Other("not socks5".into()));
    }
    let mut methods = vec![0u8; usize::from(head[1])];
    s.read_exact(&mut methods).await?;
    if !methods.contains(&0) {
        s.write_all(&[5, 0xff]).await?;
        return Err(SshError::Other("socks auth unsupported".into()));
    }
    s.write_all(&[5, 0]).await?;
    let mut req = [0u8; 4];
    s.read_exact(&mut req).await?;
    if req[1] != 1 {
        s.write_all(&[5, 7, 0, 1, 0, 0, 0, 0, 0, 0]).await?;
        return Err(SshError::Other("socks command unsupported".into()));
    }
    let host = match req[3] {
        1 => {
            let mut a = [0u8; 4];
            s.read_exact(&mut a).await?;
            std::net::Ipv4Addr::from(a).to_string()
        }
        4 => {
            let mut a = [0u8; 16];
            s.read_exact(&mut a).await?;
            std::net::Ipv6Addr::from(a).to_string()
        }
        3 => {
            let mut len = [0u8; 1];
            s.read_exact(&mut len).await?;
            let mut name = vec![0u8; usize::from(len[0])];
            s.read_exact(&mut name).await?;
            String::from_utf8_lossy(&name).into_owned()
        }
        _ => return Err(SshError::Other("socks address type".into())),
    };
    let mut p = [0u8; 2];
    s.read_exact(&mut p).await?;
    // The CONNECT reply is sent by the caller once the target is reachable.
    Ok((s, host, u16::from_be_bytes(p)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn socks5_domain_connect() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let client = tokio::spawn(async move {
            let mut c = TcpStream::connect(addr).await.unwrap();
            c.write_all(&[5, 1, 0]).await.unwrap();
            let mut r = [0u8; 2];
            c.read_exact(&mut r).await.unwrap();
            assert_eq!(r, [5, 0]);
            let mut req = vec![5, 1, 0, 3, 11];
            req.extend_from_slice(b"example.com");
            req.extend_from_slice(&443u16.to_be_bytes());
            c.write_all(&req).await.unwrap();
            let mut rep = [0u8; 10];
            c.read_exact(&mut rep).await.unwrap();
            assert_eq!(rep[1], 0);
        });
        let (sock, _) = listener.accept().await.unwrap();
        let (mut sock, host, port) = socks5_handshake(sock).await.unwrap();
        sock.write_all(&[5, 0, 0, 1, 0, 0, 0, 0, 0, 0])
            .await
            .unwrap();
        assert_eq!((host.as_str(), port), ("example.com", 443));
        client.await.unwrap();
    }
}
