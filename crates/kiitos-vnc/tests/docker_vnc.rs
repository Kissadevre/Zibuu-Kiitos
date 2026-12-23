//! Integration tests against real TigerVNC servers in Docker.
//! Run with `scripts/test-integration.sh` (they are ignored by default).

use std::time::Duration;

use kiitos_vnc::{VncError, connect, serve};
use tokio::io::{AsyncReadExt, AsyncWriteExt, DuplexStream, duplex};
use tokio::net::TcpStream;

const T: Duration = Duration::from_secs(10);
/// The fictitious password of the test image (tests/docker/vnc).
const PASSWORD: &[u8] = b"kiitos-v";

async fn tcp(var: &str) -> TcpStream {
    let addr = std::env::var(var).unwrap_or_else(|_| panic!("{var}"));
    TcpStream::connect(addr).await.unwrap()
}

/// noVNC's side of the handshake, then ServerInit; returns the size.
async fn client(mut c: DuplexStream) -> (DuplexStream, u16, u16) {
    let mut v = [0u8; 12];
    c.read_exact(&mut v).await.unwrap();
    c.write_all(b"RFB 003.008\n").await.unwrap();
    let mut types = [0u8; 2];
    c.read_exact(&mut types).await.unwrap();
    assert_eq!(types, [1, 1]);
    c.write_u8(1).await.unwrap();
    assert_eq!(c.read_u32().await.unwrap(), 0);
    c.write_u8(0).await.unwrap();
    let (w, h) = (c.read_u16().await.unwrap(), c.read_u16().await.unwrap());
    let mut pixel_format = [0u8; 16];
    c.read_exact(&mut pixel_format).await.unwrap();
    let len = c.read_u32().await.unwrap();
    let mut name = vec![0u8; len as usize];
    c.read_exact(&mut name).await.unwrap();
    (c, w, h)
}

async fn session(var: &str, password: Option<&[u8]>) {
    let authed = connect(tcp(var).await, password, T).await.unwrap();
    let (ui, bridge) = duplex(1 << 20);
    tokio::spawn(serve(authed, bridge, T));
    let (mut c, w, h) = client(ui).await;
    assert_eq!((w, h), (320, 200));
    // A full FramebufferUpdateRequest gets a FramebufferUpdate (type 0).
    c.write_all(&[3, 0, 0, 0, 0, 0, 1, 64, 0, 200])
        .await
        .unwrap();
    assert_eq!(
        tokio::time::timeout(T, c.read_u8()).await.unwrap().unwrap(),
        0
    );
}

#[tokio::test]
#[ignore = "needs Docker (scripts/test-integration.sh)"]
async fn tigervnc_with_password() {
    session("KIITOS_TEST_VNC", Some(PASSWORD)).await;
}

#[tokio::test]
#[ignore = "needs Docker (scripts/test-integration.sh)"]
async fn tigervnc_without_password() {
    session("KIITOS_TEST_VNC_OPEN", None).await;
    // A stored password is not needed by a server that asks for none.
    session("KIITOS_TEST_VNC_OPEN", Some(PASSWORD)).await;
}

#[tokio::test]
#[ignore = "needs Docker (scripts/test-integration.sh)"]
async fn tigervnc_errors() {
    let r = connect(tcp("KIITOS_TEST_VNC").await, Some(b"wrong"), T).await;
    assert!(matches!(r, Err(VncError::Auth)), "{:?}", r.err());
    let r = connect(tcp("KIITOS_TEST_VNC").await, None, T).await;
    assert!(
        matches!(r, Err(VncError::PasswordRequired)),
        "{:?}",
        r.err()
    );
}

#[tokio::test]
#[ignore = "needs Docker (scripts/test-integration.sh)"]
async fn tigervnc_shared_sessions_coexist() {
    // Two views of the same desktop (mosaic + large view): the first stays.
    let a = connect(tcp("KIITOS_TEST_VNC").await, Some(PASSWORD), T)
        .await
        .unwrap();
    let (ui_a, bridge_a) = duplex(1 << 20);
    tokio::spawn(serve(a, bridge_a, T));
    let (mut ca, _, _) = client(ui_a).await;
    session("KIITOS_TEST_VNC", Some(PASSWORD)).await;
    ca.write_all(&[3, 0, 0, 0, 0, 0, 1, 64, 0, 200])
        .await
        .unwrap();
    assert_eq!(
        tokio::time::timeout(T, ca.read_u8())
            .await
            .unwrap()
            .unwrap(),
        0
    );
}
