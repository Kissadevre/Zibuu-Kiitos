//! SFTP integration tests against the Docker OpenSSH fixture.
//! Run with `scripts/test-integration.sh` (ignored by default).

use std::sync::{Arc, Mutex};
use std::time::Duration;

use kiitos_sftp::queue::{AskConflict, ConflictDecision, Emit};
use kiitos_sftp::{
    ConflictPolicy, Endpoint, TransferEvent, TransferQueue, TransferRequest, TransferState,
};
use kiitos_ssh::{AuthCredential, ConnectTarget, HostKeyVerifier, connect_chain};
use zeroize::Zeroizing;

fn hop(address: &str, port: u16) -> ConnectTarget {
    ConnectTarget {
        label: address.into(),
        address: address.into(),
        port,
        username: "kiitos".into(),
        auth: AuthCredential::Password(Zeroizing::new("kiitos-pass".into())),
        keepalive_secs: None,
        agent_forwarding: false,
        agent_path: None,
        connect_timeout: Duration::from_secs(15),
    }
}

async fn remote(chain: Vec<ConnectTarget>, label: &str) -> Endpoint {
    let ok: HostKeyVerifier = Arc::new(|_| Box::pin(async { true }));
    let conn = connect_chain(chain, ok).await.unwrap();
    let session = kiitos_sftp::open_session(&conn).await.unwrap();
    // Keep the connection alive for the whole test.
    Box::leak(Box::new(conn));
    Endpoint::Remote {
        label: label.into(),
        session: Arc::new(session),
    }
}

async fn wait(events: &Arc<Mutex<Vec<TransferEvent>>>, id: &str) -> TransferEvent {
    for _ in 0..500 {
        if let Some(e) = events
            .lock()
            .unwrap()
            .iter()
            .rev()
            .find(|e| e.id == id)
            .cloned()
            && matches!(
                e.state,
                TransferState::Done | TransferState::Failed | TransferState::Cancelled
            )
        {
            return e;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    panic!("timeout");
}

#[tokio::test]
#[ignore = "needs Docker (scripts/test-integration.sh)"]
async fn upload_browse_and_remote_to_remote() {
    let bastion = std::env::var("KIITOS_TEST_SSH").unwrap();
    let (bh, bp) = bastion.rsplit_once(':').unwrap();
    let bp: u16 = bp.parse().unwrap();
    let a = remote(vec![hop(bh, bp)], "bastion").await;
    let b = remote(vec![hop(bh, bp), hop("target", 22)], "target").await;

    let home = a.home().await.unwrap();
    assert!(home.starts_with('/'));

    let local = std::env::temp_dir().join(format!("kiitos-sftp-it-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&local);
    std::fs::create_dir_all(local.join("site/css")).unwrap();
    std::fs::write(local.join("site/index.html"), vec![b'x'; 700_000]).unwrap();
    std::fs::write(local.join("site/css/app.css"), b"body{}").unwrap();

    let events = Arc::new(Mutex::new(Vec::new()));
    let ev = events.clone();
    let emit: Emit = Arc::new(move |e| ev.lock().unwrap().push(e));
    let ask: AskConflict = Arc::new(|_| {
        Box::pin(async {
            Some(ConflictDecision {
                policy: ConflictPolicy::Overwrite,
                apply_to_all: true,
            })
        })
    });
    let q = TransferQueue::new(2, emit, ask);

    // Upload a folder.
    let id = q
        .enqueue(TransferRequest {
            source: Endpoint::Local,
            source_label: "local".into(),
            source_path: local.join("site").display().to_string(),
            dest: a.clone(),
            dest_label: "bastion".into(),
            dest_dir: home.clone(),
            policy: ConflictPolicy::Ask,
            follow_symlinks: false,
        })
        .await;
    let done = wait(&events, &id).await;
    assert_eq!(done.state, TransferState::Done, "{done:?}");
    let listing = a.list(&format!("{home}/site")).await.unwrap();
    assert_eq!(
        listing.iter().map(|e| e.name.as_str()).collect::<Vec<_>>(),
        vec!["css", "index.html"]
    );
    assert_eq!(listing[1].size, 700_000);

    // chmod, rename, mkdir.
    a.chmod(&format!("{home}/site/index.html"), 0o600)
        .await
        .unwrap();
    let st = a
        .stat(&format!("{home}/site/index.html"))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(st.mode, Some(0o600));
    a.rename(&format!("{home}/site/css"), &format!("{home}/site/styles"))
        .await
        .unwrap();
    a.mkdir_all(&format!("{home}/x/y/z")).await.unwrap();
    assert!(a.stat(&format!("{home}/x/y/z")).await.unwrap().is_some());

    // Remote → remote (bastion → target through the client).
    let thome = b.home().await.unwrap();
    let id = q
        .enqueue(TransferRequest {
            source: a.clone(),
            source_label: "bastion".into(),
            source_path: format!("{home}/site"),
            dest: b.clone(),
            dest_label: "target".into(),
            dest_dir: thome.clone(),
            policy: ConflictPolicy::Overwrite,
            follow_symlinks: false,
        })
        .await;
    assert_eq!(wait(&events, &id).await.state, TransferState::Done);
    assert_eq!(
        b.stat(&format!("{thome}/site/index.html"))
            .await
            .unwrap()
            .unwrap()
            .size,
        700_000
    );

    // Download back and delete remotely.
    let down = local.join("down");
    std::fs::create_dir_all(&down).unwrap();
    let id = q
        .enqueue(TransferRequest {
            source: b.clone(),
            source_label: "target".into(),
            source_path: format!("{thome}/site/styles/app.css"),
            dest: Endpoint::Local,
            dest_label: "local".into(),
            dest_dir: down.display().to_string(),
            policy: ConflictPolicy::Overwrite,
            follow_symlinks: false,
        })
        .await;
    assert_eq!(wait(&events, &id).await.state, TransferState::Done);
    assert_eq!(std::fs::read(down.join("app.css")).unwrap(), b"body{}");
    a.remove(&format!("{home}/site")).await.unwrap();
    assert!(a.stat(&format!("{home}/site")).await.unwrap().is_none());
    std::fs::remove_dir_all(&local).unwrap();
}
