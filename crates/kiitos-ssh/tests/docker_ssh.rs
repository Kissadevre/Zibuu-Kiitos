//! Integration tests against real OpenSSH servers in Docker.
//! Run with `scripts/test-integration.sh` (they are ignored by default).

use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use kiitos_ssh::shell::{ShellEvent, ShellInput, open_shell};
use kiitos_ssh::{AuthCredential, ConnectTarget, HostKeyVerifier, connect_chain, keys};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::sync::mpsc;
use zeroize::Zeroizing;

fn env() -> (String, u16, String, u16) {
    let bastion = std::env::var("KIITOS_TEST_SSH").expect("KIITOS_TEST_SSH");
    let target = std::env::var("KIITOS_TEST_SSH_TARGET").unwrap_or_else(|_| "target:22".into());
    let (bh, bp) = bastion.rsplit_once(':').unwrap();
    let (th, tp) = target.rsplit_once(':').unwrap();
    (
        bh.into(),
        bp.parse().unwrap(),
        th.into(),
        tp.parse().unwrap(),
    )
}

fn accept_all(counter: Arc<AtomicUsize>) -> HostKeyVerifier {
    Arc::new(move |info| {
        assert!(info.fingerprint_sha256.starts_with("SHA256:"));
        counter.fetch_add(1, Ordering::SeqCst);
        Box::pin(async { true })
    })
}

fn target(address: &str, port: u16, auth: AuthCredential) -> ConnectTarget {
    ConnectTarget {
        label: address.into(),
        address: address.into(),
        port,
        username: "kiitos".into(),
        auth,
        keepalive_secs: Some(10),
        agent_forwarding: false,
        agent_path: None,
        connect_timeout: Duration::from_secs(15),
    }
}

fn password() -> AuthCredential {
    AuthCredential::Password(Zeroizing::new("kiitos-pass".into()))
}

#[tokio::test]
#[ignore = "needs Docker (scripts/test-integration.sh)"]
async fn server_overview_with_busybox() {
    let (bh, bp, _, _) = env();
    let seen = Arc::new(AtomicUsize::new(0));
    let conn = connect_chain(vec![target(&bh, bp, password())], accept_all(seen.clone()))
        .await
        .unwrap();
    let read = async |first| {
        let quoted = kiitos_stats::command(first).replace('\'', r"'\''");
        let out = conn
            .exec(&format!("sh -c '{quoted}'"), 1 << 20)
            .await
            .unwrap();
        out.stdout
    };
    let (stats, sample) = kiitos_stats::parse(&read(true).await, None).unwrap();
    assert!(stats.os.unwrap().starts_with("Alpine"));
    assert!(stats.cpu_percent.is_some() && stats.memory.is_some());
    assert_eq!(stats.disks[0].mount, "/");
    assert!(stats.top_memory.iter().any(|p| p.name.starts_with("sshd")));
    tokio::time::sleep(Duration::from_millis(300)).await;
    let (stats, _) = kiitos_stats::parse(&read(false).await, Some(&sample)).unwrap();
    assert!(stats.cpu_percent.is_some() && !stats.network.is_empty());
}

#[tokio::test]
#[ignore = "needs Docker (scripts/test-integration.sh)"]
async fn password_exec_and_rejected_host_key() {
    let (bh, bp, _, _) = env();
    let seen = Arc::new(AtomicUsize::new(0));
    let conn = connect_chain(vec![target(&bh, bp, password())], accept_all(seen.clone()))
        .await
        .unwrap();
    let out = conn
        .exec("echo hello; echo err >&2; exit 3", 4096)
        .await
        .unwrap();
    assert_eq!(out.stdout.trim(), "hello");
    assert_eq!(out.stderr.trim(), "err");
    assert_eq!(out.exit_code, Some(3));
    // Commands that read stdin end because they receive EOF.
    let cat = tokio::time::timeout(Duration::from_secs(5), conn.exec("cat; echo done", 4096))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(cat.stdout.trim(), "done");
    assert_eq!(seen.load(Ordering::SeqCst), 1);

    let reject: HostKeyVerifier = Arc::new(|_| Box::pin(async { false }));
    assert!(
        connect_chain(vec![target(&bh, bp, password())], reject)
            .await
            .is_err()
    );

    let bad = AuthCredential::Password(Zeroizing::new("wrong".into()));
    let err = connect_chain(vec![target(&bh, bp, bad)], accept_all(seen))
        .await
        .unwrap_err();
    assert_eq!(err.code(), "ssh_auth_failed");
}

#[tokio::test]
#[ignore = "needs Docker (scripts/test-integration.sh)"]
async fn deploy_key_then_key_auth_through_jump_host() {
    let (bh, bp, th, tp) = env();
    let seen = Arc::new(AtomicUsize::new(0));
    let key = keys::generate(keys::KeyAlgorithm::Ed25519, "kiitos-it").unwrap();

    // Deploy the key on the target through the bastion, using passwords.
    let conn = connect_chain(
        vec![target(&bh, bp, password()), target(&th, tp, password())],
        accept_all(seen.clone()),
    )
    .await
    .unwrap();
    let out = conn
        .exec(&keys::deploy_command(&key.info.public_key), 4096)
        .await
        .unwrap();
    assert!(out.stdout.contains("KIITOS_DEPLOYED"), "{out:?}");
    // Idempotent.
    conn.exec(&keys::deploy_command(&key.info.public_key), 4096)
        .await
        .unwrap();
    let lines = conn
        .exec("grep -c kiitos-it ~/.ssh/authorized_keys", 4096)
        .await
        .unwrap();
    assert_eq!(lines.stdout.trim(), "1");
    conn.disconnect().await;

    // Key auth on the target, still through the bastion.
    let key_auth = AuthCredential::Key {
        private_key: key.openssh_private.clone(),
        passphrase: None,
    };
    let conn = connect_chain(
        vec![target(&bh, bp, password()), target(&th, tp, key_auth)],
        accept_all(seen.clone()),
    )
    .await
    .unwrap();
    let host = conn.exec("hostname", 4096).await.unwrap();
    assert!(!host.stdout.trim().is_empty());
    assert_eq!(seen.load(Ordering::SeqCst), 4);
}

#[tokio::test]
#[ignore = "needs Docker (scripts/test-integration.sh)"]
async fn interactive_shell_resize_and_exit() {
    let (bh, bp, _, _) = env();
    let conn = connect_chain(
        vec![target(&bh, bp, password())],
        accept_all(Arc::default()),
    )
    .await
    .unwrap();
    let (tx, mut rx) = mpsc::unbounded_channel();
    let mut env = BTreeMap::new();
    env.insert("LANG".to_string(), "C.UTF-8".to_string());
    let input = open_shell(&conn, 100, 30, &env, Some("export KIITOS_X=42"), tx)
        .await
        .unwrap();
    input
        .send(ShellInput::Resize {
            cols: 120,
            rows: 40,
        })
        .unwrap();
    input
        .send(ShellInput::Data(
            b"echo marker-$KIITOS_X; stty size; exit 7\n".to_vec(),
        ))
        .unwrap();
    let mut out = Vec::new();
    let mut code = None;
    while let Some(ev) = tokio::time::timeout(Duration::from_secs(10), rx.recv())
        .await
        .unwrap()
    {
        match ev {
            ShellEvent::Output(d) => out.extend(d),
            ShellEvent::Exit(c) => {
                code = c;
                break;
            }
        }
    }
    let text = String::from_utf8_lossy(&out);
    assert!(text.contains("marker-42"), "{text}");
    assert!(text.contains("40 120"), "{text}");
    assert_eq!(code, Some(7));
}

#[tokio::test]
#[ignore = "needs Docker (scripts/test-integration.sh)"]
async fn local_and_dynamic_forwards() {
    let (bh, bp, th, tp) = env();
    let conn = Arc::new(
        connect_chain(
            vec![target(&bh, bp, password())],
            accept_all(Arc::default()),
        )
        .await
        .unwrap(),
    );

    // Local forward to the target's SSH port: expect its banner.
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    drop(listener);
    let fwd = kiitos_ssh::forward::start_local(conn.clone(), "127.0.0.1", port, th.clone(), tp)
        .await
        .unwrap();
    let mut s = tokio::net::TcpStream::connect(("127.0.0.1", port))
        .await
        .unwrap();
    let mut banner = [0u8; 8];
    s.read_exact(&mut banner).await.unwrap();
    assert_eq!(&banner, b"SSH-2.0-");
    fwd.stop().await;
    // Stopping the forward closes connections already established.
    let mut rest = Vec::new();
    let closed = tokio::time::timeout(Duration::from_secs(5), s.read_to_end(&mut rest)).await;
    assert!(closed.is_ok(), "connection still open after stop");

    // SOCKS5 to the same place.
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let sport = listener.local_addr().unwrap().port();
    drop(listener);
    let socks = kiitos_ssh::forward::start_dynamic(conn.clone(), "127.0.0.1", sport)
        .await
        .unwrap();
    let mut s = tokio::net::TcpStream::connect(("127.0.0.1", sport))
        .await
        .unwrap();
    s.write_all(&[5, 1, 0]).await.unwrap();
    let mut r = [0u8; 2];
    s.read_exact(&mut r).await.unwrap();
    let mut req = vec![5, 1, 0, 3, u8::try_from(th.len()).unwrap()];
    req.extend_from_slice(th.as_bytes());
    req.extend_from_slice(&tp.to_be_bytes());
    s.write_all(&req).await.unwrap();
    let mut rep = [0u8; 10];
    s.read_exact(&mut rep).await.unwrap();
    s.read_exact(&mut banner).await.unwrap();
    assert_eq!(&banner, b"SSH-2.0-");
    socks.stop().await;
}

#[tokio::test]
#[ignore = "needs Docker (scripts/test-integration.sh)"]
async fn abandoned_command_is_terminated() {
    let (bh, bp, _, _) = env();
    let conn = connect_chain(
        vec![target(&bh, bp, password())],
        accept_all(Arc::default()),
    )
    .await
    .unwrap();
    let marker = format!("/tmp/kiitos-kill-{}", std::process::id());
    let cmd = format!("sleep 3; touch {marker}");
    let run = conn.exec_streaming(&cmd, None, |_, _| {});
    assert!(
        tokio::time::timeout(Duration::from_millis(500), run)
            .await
            .is_err()
    );
    tokio::time::sleep(Duration::from_secs(4)).await;
    let out = conn
        .exec(
            &format!("test -e {marker} && echo exists || echo gone"),
            1024,
        )
        .await
        .unwrap();
    assert_eq!(out.stdout.trim(), "gone");
}

/// The sudo invocation Kiitos uses (app/src-tauri/src/remote.rs): the
/// password goes through stdin with `-k -S -p ''`, so even with a cached sudo
/// session it is consumed by sudo and never reaches the command.
#[tokio::test]
#[ignore = "needs Docker (scripts/test-integration.sh)"]
async fn sudo_password_through_stdin_never_reaches_the_command() {
    let (bh, bp, _, _) = env();
    let conn = connect_chain(
        vec![target(&bh, bp, password())],
        accept_all(Arc::new(AtomicUsize::new(0))),
    )
    .await
    .unwrap();
    let nopass = conn.exec("sudo -n true", 4096).await.unwrap();
    assert_ne!(nopass.exit_code, Some(0), "this user needs a password");

    let run = |cmd: &'static str, pw: &'static str| {
        let conn = &conn;
        async move {
            let (mut out, mut err) = (Vec::new(), Vec::new());
            let code = conn
                .exec_streaming(
                    &format!("sudo -k -S -p '' -- sh -c '{cmd}'"),
                    Some(format!("{pw}\n").into_bytes()),
                    |d, is_err| {
                        if is_err {
                            err.extend_from_slice(d)
                        } else {
                            out.extend_from_slice(d)
                        }
                    },
                )
                .await
                .unwrap();
            (
                code,
                String::from_utf8_lossy(&out).into_owned(),
                String::from_utf8_lossy(&err).into_owned(),
            )
        }
    };
    // Twice: the second run would have a cached sudo session without `-k`.
    for _ in 0..2 {
        let (code, out, _) = run("id -u; cat", "kiitos-pass").await;
        assert_eq!(code, Some(0));
        assert_eq!(out.trim(), "0", "root, and `cat` got nothing: {out:?}");
    }
    let (code, out, _) = run("cat /srv/root-only/app.conf | base64", "kiitos-pass").await;
    assert_eq!(code, Some(0));
    assert_eq!(out.trim(), "c2VjcmV0LWNvbmZpZwo=");
    // A NOPASSWD rule makes sudo skip the password: the command's input is
    // /dev/null (as Kiitos runs it), so the password never reaches it.
    let (code, _, _) = run("echo \"kiitos ALL=(ALL) NOPASSWD: ALL\" > /etc/sudoers.d/zz-nopass; chmod 0440 /etc/sudoers.d/zz-nopass", "kiitos-pass").await;
    assert_eq!(code, Some(0));
    let (code, out, _) = run("exec </dev/null; cat; echo end", "kiitos-pass").await;
    assert_eq!(code, Some(0));
    assert_eq!(
        out.trim(),
        "end",
        "the password leaked to the command: {out:?}"
    );
    let (code, _, _) = run("rm -f /etc/sudoers.d/zz-nopass", "kiitos-pass").await;
    assert_eq!(code, Some(0));
    let (code, _, err) = run("true", "wrong").await;
    assert_ne!(code, Some(0));
    let err = err.to_lowercase();
    assert!(
        err.contains("incorrect password")
            || err.contains("sorry, try again")
            || err.contains("no password was provided"),
        "{err}"
    );
}
