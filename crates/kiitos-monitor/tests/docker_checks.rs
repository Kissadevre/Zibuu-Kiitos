//! Database checks against real servers (scripts/test-integration.sh).

use std::time::Duration;

use kiitos_monitor::checks::{CheckConfig, DbEngine};
use kiitos_monitor::{CheckStatus, run_check};

async fn check(
    engine: DbEngine,
    url_env: &str,
    password: &str,
    query: Option<&str>,
) -> CheckStatus {
    kiitos_monitor::init_crypto();
    let url = std::env::var(url_env).unwrap();
    let cfg = CheckConfig::Database {
        engine,
        url,
        password: password.into(),
        query: query.map(Into::into),
    };
    let out = run_check(&cfg, Duration::from_secs(15), None).await;
    eprintln!("{engine:?}: {out:?}");
    out.status
}

#[tokio::test]
#[ignore = "needs Docker (scripts/test-integration.sh)"]
async fn mariadb_postgres_redis() {
    assert_eq!(
        check(
            DbEngine::Mysql,
            "KIITOS_TEST_MARIADB",
            "kiitos-db",
            Some("SELECT VERSION()")
        )
        .await,
        CheckStatus::Up
    );
    assert_eq!(
        check(DbEngine::Mysql, "KIITOS_TEST_MARIADB", "wrong", None).await,
        CheckStatus::Down
    );
    assert_eq!(
        check(
            DbEngine::Postgres,
            "KIITOS_TEST_POSTGRES",
            "kiitos-db",
            None
        )
        .await,
        CheckStatus::Up
    );
    assert_eq!(
        check(
            DbEngine::Postgres,
            "KIITOS_TEST_POSTGRES",
            "kiitos-db",
            Some("SELECT * FROM nope")
        )
        .await,
        CheckStatus::Down
    );
    assert_eq!(
        check(DbEngine::Redis, "KIITOS_TEST_REDIS", "kiitos-db", None).await,
        CheckStatus::Up
    );
    assert_eq!(
        check(DbEngine::Redis, "KIITOS_TEST_REDIS", "wrong", None).await,
        CheckStatus::Down
    );
}

#[tokio::test]
#[ignore = "needs Docker (scripts/test-integration.sh)"]
async fn tcp_and_ssh_banner_port() {
    let addr = std::env::var("KIITOS_TEST_SSH").unwrap();
    let (host, port) = addr.rsplit_once(':').unwrap();
    let cfg = CheckConfig::Tcp {
        host: host.into(),
        port: port.parse().unwrap(),
        degraded_ms: None,
    };
    assert_eq!(
        run_check(&cfg, Duration::from_secs(5), None).await.status,
        CheckStatus::Up
    );
}
