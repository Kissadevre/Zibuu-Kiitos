//! Client against a real Zabbix 7.0 (scripts/test-zabbix.sh).

use std::time::Duration;

use kiitos_zabbix::Client;

#[tokio::test]
#[ignore = "needs Docker (scripts/test-zabbix.sh)"]
async fn real_zabbix_7() {
    kiitos_monitor::init_crypto();
    let url = std::env::var("KIITOS_TEST_ZABBIX_URL").unwrap();
    let token = std::env::var("KIITOS_TEST_ZABBIX_TOKEN").unwrap();
    assert!(!token.is_empty(), "login failed");
    let c = Client::new(&url, &token, true, Duration::from_secs(20)).unwrap();
    let v = c.version().await.unwrap();
    assert!(v.starts_with("7.0"), "{v}");
    c.check_auth().await.unwrap();
    let hosts = c.hosts().await.unwrap();
    let server = hosts
        .iter()
        .find(|h| h.host == "Zabbix server")
        .expect("default host");
    assert!(
        server.groups.iter().any(|g| g == "Zabbix servers"),
        "{:?}",
        server.groups
    );
    let items = c.items(&server.hostid, None).await.unwrap();
    assert!(!items.is_empty());
    let numeric = items
        .iter()
        .find(|i| i.value_type == 0 || i.value_type == 3)
        .unwrap();
    let now = i64::try_from(
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs(),
    )
    .unwrap();
    c.series(numeric, now - 3600, now).await.unwrap();
    c.series(numeric, now - 7 * 86_400, now).await.unwrap();
    let problems = c.problems(&[], 0).await.unwrap();
    if let Some(p) = problems.first() {
        c.acknowledge(
            std::slice::from_ref(&p.eventid),
            Some("Kiitos integration test"),
        )
        .await
        .unwrap();
    }
    let bad = Client::new(&url, "invalid-token", true, Duration::from_secs(20)).unwrap();
    assert_eq!(bad.check_auth().await.unwrap_err().code(), "zabbix_api");
}
