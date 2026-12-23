//! VNC (RFB) negotiation for Kiitos (ADR 0011).
//!
//! Kiitos authenticates with the VNC server itself — no password or the
//! classic VNC password (DES challenge) — and then presents the interface
//! (noVNC) with an RFB 3.8 server that asks for no authentication. After
//! that handshake every byte passes through untouched, except the
//! `ClientInit` shared flag, which is always set so that several views of
//! the same desktop (mosaic and large view) do not disconnect each other.

use std::time::Duration;

use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use zeroize::Zeroizing;

const NONE: u8 = 1;
const VNC_AUTH: u8 = 2;
/// Longest failure reason read from a server.
const MAX_REASON: u32 = 4096;
/// The classic VNC password uses at most 8 bytes.
pub const MAX_PASSWORD: usize = 8;

#[derive(Debug, thiserror::Error)]
pub enum VncError {
    #[error("connection: {0}")]
    Io(#[from] std::io::Error),
    #[error("no answer from the VNC server")]
    Timeout,
    #[error("unexpected answer from the VNC server")]
    Protocol,
    #[error("wrong VNC password")]
    Auth,
    #[error("the VNC server asks for a password")]
    PasswordRequired,
    #[error("unsupported VNC authentication (server offers {0:?})")]
    UnsupportedAuth(Vec<u8>),
    #[error("the VNC server refused the connection: {0}")]
    Refused(String),
}

impl VncError {
    /// Stable code for the interface.
    pub fn code(&self) -> &'static str {
        match self {
            VncError::Io(_) => "vnc_io",
            VncError::Timeout => "vnc_timeout",
            VncError::Protocol => "vnc_protocol",
            VncError::Auth => "vnc_auth",
            VncError::PasswordRequired => "vnc_password_required",
            VncError::UnsupportedAuth(_) => "vnc_unsupported_auth",
            VncError::Refused(_) => "vnc_refused",
        }
    }
}

pub type Result<T> = std::result::Result<T, VncError>;

/// A server connection that passed the security handshake: the next
/// message it expects is `ClientInit`.
pub struct Authenticated<S> {
    stream: S,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Version {
    V3_3,
    V3_7,
    V3_8,
}

async fn read_reason<S: AsyncRead + Unpin>(s: &mut S) -> Result<String> {
    let len = s.read_u32().await?;
    if len > MAX_REASON {
        return Err(VncError::Protocol);
    }
    let mut buf = vec![0; len as usize];
    s.read_exact(&mut buf).await?;
    Ok(String::from_utf8_lossy(&buf).into_owned())
}

/// The DES response to a VNC authentication challenge: the password (8
/// bytes, zero padded) with each byte's bits reversed is the key.
pub fn vnc_auth_response(password: &[u8], challenge: &[u8; 16]) -> [u8; 16] {
    use des::cipher::{BlockCipherEncrypt, KeyInit};
    let mut key = Zeroizing::new([0u8; 8]);
    for (k, p) in key.iter_mut().zip(password.iter().take(MAX_PASSWORD)) {
        *k = p.reverse_bits();
    }
    let cipher = des::Des::new_from_slice(key.as_slice()).expect("8-byte key");
    let mut out = *challenge;
    for block in out.as_chunks_mut::<8>().0 {
        cipher.encrypt_block(block.into());
    }
    out
}

/// Negotiates with the VNC server and authenticates (within `timeout`).
pub async fn connect<S: AsyncRead + AsyncWrite + Unpin>(
    stream: S,
    password: Option<&[u8]>,
    timeout: Duration,
) -> Result<Authenticated<S>> {
    tokio::time::timeout(timeout, negotiate(stream, password))
        .await
        .map_err(|_| VncError::Timeout)?
}

async fn negotiate<S: AsyncRead + AsyncWrite + Unpin>(
    mut s: S,
    password: Option<&[u8]>,
) -> Result<Authenticated<S>> {
    let mut banner = [0u8; 12];
    s.read_exact(&mut banner).await?;
    if &banner[..4] != b"RFB " || banner[7] != b'.' || banner[11] != b'\n' {
        return Err(VncError::Protocol);
    }
    let num = |b: &[u8]| -> Result<u32> {
        std::str::from_utf8(b)
            .ok()
            .and_then(|t| t.parse().ok())
            .ok_or(VncError::Protocol)
    };
    let (major, minor) = (num(&banner[4..7])?, num(&banner[8..11])?);
    if major != 3 {
        return Err(VncError::Protocol);
    }
    // 3.3–3.6 behave as 3.3; Apple's 3.889 and later minors as 3.8.
    let version = match minor {
        0..=6 => Version::V3_3,
        7 => Version::V3_7,
        _ => Version::V3_8,
    };
    let reply: &[u8; 12] = match version {
        Version::V3_3 => b"RFB 003.003\n",
        Version::V3_7 => b"RFB 003.007\n",
        Version::V3_8 => b"RFB 003.008\n",
    };
    s.write_all(reply).await?;
    s.flush().await?;

    let chosen = if version == Version::V3_3 {
        // The server picks: 0 failure, 1 none, 2 VNC authentication.
        match s.read_u32().await? {
            0 => return Err(VncError::Refused(read_reason(&mut s).await?)),
            1 => NONE,
            2 => VNC_AUTH,
            other => return Err(VncError::UnsupportedAuth(vec![other.min(255) as u8])),
        }
    } else {
        let count = s.read_u8().await?;
        if count == 0 {
            return Err(VncError::Refused(read_reason(&mut s).await?));
        }
        let mut types = vec![0u8; count as usize];
        s.read_exact(&mut types).await?;
        let chosen = match password {
            Some(_) if types.contains(&VNC_AUTH) => VNC_AUTH,
            _ if types.contains(&NONE) => NONE,
            None if types.contains(&VNC_AUTH) => return Err(VncError::PasswordRequired),
            _ => return Err(VncError::UnsupportedAuth(types)),
        };
        s.write_all(&[chosen]).await?;
        s.flush().await?;
        chosen
    };

    if chosen == VNC_AUTH {
        let password = password.ok_or(VncError::PasswordRequired)?;
        let mut challenge = [0u8; 16];
        s.read_exact(&mut challenge).await?;
        let response = Zeroizing::new(vnc_auth_response(password, &challenge));
        s.write_all(response.as_slice()).await?;
        s.flush().await?;
    }
    // SecurityResult: always in 3.8; before, only after VNC authentication.
    if chosen == VNC_AUTH || version == Version::V3_8 {
        match s.read_u32().await? {
            0 => {}
            _ if version == Version::V3_8 => {
                // The reason ("Authentication failed", "Too many attempts").
                let _ = read_reason(&mut s).await;
                return Err(VncError::Auth);
            }
            _ => return Err(VncError::Auth),
        }
    }
    Ok(Authenticated { stream: s })
}

/// Serves the interface (an RFB 3.8 client) over `client`: a handshake
/// without authentication, the shared `ClientInit` to the server, then
/// both directions untouched until either side closes (then both close). `timeout` bounds the
/// client handshake.
pub async fn serve<S, C>(server: Authenticated<S>, mut client: C, timeout: Duration) -> Result<()>
where
    S: AsyncRead + AsyncWrite + Unpin,
    C: AsyncRead + AsyncWrite + Unpin,
{
    let mut s = server.stream;
    tokio::time::timeout(timeout, async {
        client.write_all(b"RFB 003.008\n").await?;
        client.flush().await?;
        let mut version = [0u8; 12];
        client.read_exact(&mut version).await?;
        if &version[..4] != b"RFB " {
            return Err(VncError::Protocol);
        }
        client.write_all(&[1, NONE]).await?;
        client.flush().await?;
        if client.read_u8().await? != NONE {
            return Err(VncError::Protocol);
        }
        client.write_all(&0u32.to_be_bytes()).await?;
        client.flush().await?;
        // ClientInit: always shared.
        client.read_u8().await?;
        s.write_all(&[1]).await?;
        s.flush().await?;
        // ServerInit (size, pixel format, name) also within the timeout, so a
        // server that stalls here does not leave the view "connecting".
        let mut init = [0u8; 24];
        s.read_exact(&mut init).await?;
        let name_len = u32::from_be_bytes([init[20], init[21], init[22], init[23]]);
        if name_len > MAX_REASON {
            return Err(VncError::Protocol);
        }
        let mut name = vec![0u8; name_len as usize];
        s.read_exact(&mut name).await?;
        client.write_all(&init).await?;
        client.write_all(&name).await?;
        client.flush().await?;
        Ok(())
    })
    .await
    .map_err(|_| VncError::Timeout)??;
    // Either side ending ends the session (a server that closes must not
    // wait for the interface to close too).
    let (mut cr, mut cw) = tokio::io::split(client);
    let (mut sr, mut sw) = tokio::io::split(s);
    tokio::select! {
        r = tokio::io::copy(&mut sr, &mut cw) => { r?; }
        r = tokio::io::copy(&mut cr, &mut sw) => { r?; }
    }
    let _ = cw.shutdown().await;
    let _ = sw.shutdown().await;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::duplex;

    const T: Duration = Duration::from_secs(2);

    #[test]
    fn des_response_matches_reference() {
        // Reference computed independently with OpenSSL: DES-ECB, key =
        // "password" with each byte's bits reversed (0e86ceceeef64e26),
        // challenge 00 01 … 0f.
        let challenge: [u8; 16] = std::array::from_fn(|i| i as u8);
        let expected = [
            0xb8, 0x66, 0x92, 0x41, 0x25, 0xc8, 0xee, 0xbb, 0x9d, 0xeb, 0xc1, 0xdb, 0x61, 0xc5,
            0x38, 0xe2,
        ];
        assert_eq!(vnc_auth_response(b"password", &challenge), expected);
        // Bytes past the eighth are ignored, as servers do.
        assert_eq!(vnc_auth_response(b"password-long", &challenge), expected);
    }

    /// A fake VNC server: `version` banner, offered `types`, and the
    /// password it accepts (`None`: accepts anything without asking).
    async fn server(
        mut s: tokio::io::DuplexStream,
        version: &'static [u8; 12],
        types: Vec<u8>,
        accept: Option<&'static [u8]>,
    ) {
        s.write_all(version).await.unwrap();
        let mut v = [0u8; 12];
        s.read_exact(&mut v).await.unwrap();
        let v38 = &v == b"RFB 003.008\n";
        let chosen = if &v == b"RFB 003.003\n" {
            let t = if accept.is_some() { 2u32 } else { 1 };
            s.write_u32(t).await.unwrap();
            t as u8
        } else {
            s.write_u8(types.len() as u8).await.unwrap();
            s.write_all(&types).await.unwrap();
            match s.read_u8().await {
                Ok(c) => c,
                Err(_) => return,
            }
        };
        if chosen == 2 {
            let challenge = [7u8; 16];
            s.write_all(&challenge).await.unwrap();
            let mut resp = [0u8; 16];
            s.read_exact(&mut resp).await.unwrap();
            let ok = resp == vnc_auth_response(accept.unwrap(), &challenge);
            s.write_u32(if ok { 0 } else { 1 }).await.unwrap();
            if !ok {
                if v38 {
                    let why = b"Authentication failed";
                    s.write_u32(why.len() as u32).await.unwrap();
                    s.write_all(why).await.unwrap();
                }
                return;
            }
        } else if v38 {
            s.write_u32(0).await.unwrap();
        }
        // ClientInit, then a fake ServerInit and an echo of whatever comes.
        let shared = s.read_u8().await.unwrap();
        // ServerInit: 640x400, a pixel format, then the name "x"; the shared
        // flag is echoed in the first pixel-format byte for the assertion.
        let mut init = vec![2u8, 128, 1, 144, shared, 0xAB];
        init.extend_from_slice(&[0u8; 14]);
        init.extend_from_slice(&1u32.to_be_bytes());
        init.push(b'x');
        s.write_all(&init).await.unwrap();
        let mut buf = [0u8; 64];
        loop {
            match s.read(&mut buf).await {
                Ok(0) | Err(_) => return,
                Ok(n) => s.write_all(&buf[..n]).await.unwrap(),
            }
        }
    }

    /// Runs the interface side of the handshake as noVNC would.
    async fn novnc(mut c: tokio::io::DuplexStream) -> tokio::io::DuplexStream {
        let mut v = [0u8; 12];
        c.read_exact(&mut v).await.unwrap();
        assert_eq!(&v, b"RFB 003.008\n");
        c.write_all(b"RFB 003.008\n").await.unwrap();
        let mut types = [0u8; 2];
        c.read_exact(&mut types).await.unwrap();
        assert_eq!(
            types,
            [1, NONE],
            "the interface never sees a password prompt"
        );
        c.write_u8(NONE).await.unwrap();
        assert_eq!(c.read_u32().await.unwrap(), 0);
        c.write_u8(0).await.unwrap(); // ClientInit, not shared
        c
    }

    async fn session(
        version: &'static [u8; 12],
        types: Vec<u8>,
        accept: Option<&'static [u8]>,
        password: Option<&'static [u8]>,
    ) -> Result<()> {
        let (a, b) = duplex(4096);
        tokio::spawn(server(b, version, types, accept));
        let authed = connect(a, password, T).await?;
        let (ui, bridge) = duplex(4096);
        let serving = tokio::spawn(serve(authed, bridge, T));
        let mut ui = novnc(ui).await;
        let mut init = [0u8; 25];
        ui.read_exact(&mut init).await.unwrap();
        assert_eq!(
            &init[..4],
            &[2, 128, 1, 144],
            "ServerInit reaches the interface"
        );
        assert_eq!(
            &init[4..6],
            &[1, 0xAB],
            "ClientInit reaches the server as shared"
        );
        ui.write_all(b"hola").await.unwrap();
        let mut echo = [0u8; 4];
        ui.read_exact(&mut echo).await.unwrap();
        assert_eq!(&echo, b"hola");
        drop(ui);
        let _ = serving.await;
        Ok(())
    }

    #[tokio::test]
    async fn rfb_38_with_password() {
        session(
            b"RFB 003.008\n",
            vec![19, 2],
            Some(b"secreto"),
            Some(b"secreto"),
        )
        .await
        .unwrap();
    }

    #[tokio::test]
    async fn rfb_38_without_password() {
        session(b"RFB 003.008\n", vec![1], None, None)
            .await
            .unwrap();
    }

    #[tokio::test]
    async fn rfb_37_and_33_and_apple_banner() {
        session(b"RFB 003.007\n", vec![2], Some(b"pw"), Some(b"pw"))
            .await
            .unwrap();
        session(b"RFB 003.003\n", vec![], Some(b"pw"), Some(b"pw"))
            .await
            .unwrap();
        session(b"RFB 003.003\n", vec![], None, None).await.unwrap();
        session(b"RFB 003.889\n", vec![1, 2], Some(b"pw"), Some(b"pw"))
            .await
            .unwrap();
    }

    #[tokio::test]
    async fn errors_are_classified() {
        let r = session(b"RFB 003.008\n", vec![2], Some(b"right"), Some(b"wrong")).await;
        assert!(matches!(r, Err(VncError::Auth)), "{r:?}");
        let r = session(b"RFB 003.008\n", vec![2], Some(b"right"), None).await;
        assert!(matches!(r, Err(VncError::PasswordRequired)), "{r:?}");
        let r = session(b"RFB 003.008\n", vec![19, 30], None, Some(b"pw")).await;
        assert!(
            matches!(r, Err(VncError::UnsupportedAuth(ref t)) if t == &[19, 30]),
            "{r:?}"
        );
    }

    #[tokio::test]
    async fn server_closing_ends_the_session() {
        let (a, mut b) = duplex(4096);
        tokio::spawn(async move {
            b.write_all(b"RFB 003.008\n").await.unwrap();
            let mut v = [0u8; 12];
            b.read_exact(&mut v).await.unwrap();
            b.write_all(&[1, NONE]).await.unwrap();
            b.read_u8().await.unwrap();
            b.write_u32(0).await.unwrap();
            b.read_u8().await.unwrap(); // ClientInit
            let mut init = vec![0u8; 20];
            init.extend_from_slice(&0u32.to_be_bytes());
            b.write_all(&init).await.unwrap();
            // The server goes away (normal close).
        });
        let authed = connect(a, None, T).await.unwrap();
        let (ui, bridge) = duplex(4096);
        let serving = tokio::spawn(serve(authed, bridge, T));
        let _ui = novnc(ui).await; // the interface stays open
        tokio::time::timeout(T, serving)
            .await
            .expect("serve ends when the server closes")
            .unwrap()
            .unwrap();
    }

    #[tokio::test]
    async fn stalled_server_init_times_out() {
        let (a, mut b) = duplex(4096);
        tokio::spawn(async move {
            b.write_all(b"RFB 003.008\n").await.unwrap();
            let mut v = [0u8; 12];
            b.read_exact(&mut v).await.unwrap();
            b.write_all(&[1, NONE]).await.unwrap();
            b.read_u8().await.unwrap();
            b.write_u32(0).await.unwrap();
            b.read_u8().await.unwrap(); // ClientInit, then nothing
            tokio::time::sleep(Duration::from_secs(5)).await;
        });
        let authed = connect(a, None, T).await.unwrap();
        let (ui, bridge) = duplex(4096);
        let serving = tokio::spawn(serve(authed, bridge, Duration::from_millis(300)));
        let _ui = novnc(ui).await;
        assert!(matches!(serving.await.unwrap(), Err(VncError::Timeout)));
    }

    #[tokio::test]
    async fn refusals_and_garbage() {
        let (a, mut b) = duplex(1024);
        tokio::spawn(async move {
            b.write_all(b"RFB 003.008\n").await.unwrap();
            let mut v = [0u8; 12];
            b.read_exact(&mut v).await.unwrap();
            b.write_u8(0).await.unwrap();
            let why = b"Too many connections";
            b.write_u32(why.len() as u32).await.unwrap();
            b.write_all(why).await.unwrap();
        });
        assert!(
            matches!(connect(a, None, T).await, Err(VncError::Refused(ref w)) if w == "Too many connections")
        );

        let (a, mut b) = duplex(1024);
        tokio::spawn(async move { b.write_all(b"SSH-2.0-Open").await.unwrap() });
        assert!(matches!(connect(a, None, T).await, Err(VncError::Protocol)));

        let (a, _b) = duplex(1024);
        assert!(matches!(
            connect(a, None, Duration::from_millis(100)).await,
            Err(VncError::Timeout)
        ));
    }
}
