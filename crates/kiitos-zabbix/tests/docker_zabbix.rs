//! Client against a real Zabbix 7.0 (scripts/test-zabbix.sh).

use std::time::Duration;

use kiitos_zabbix::{Client, ZProblemUpdate};
use serde_json::{Value, json};

async fn rpc(url: &str, token: &str, method: &str, params: Value) -> Value {
    let body = json!({ "jsonrpc": "2.0", "method": method, "params": params, "id": 1 });
    let v: Value = reqwest::Client::new()
        .post(kiitos_zabbix::endpoint(url))
        .bearer_auth(token)
        .json(&body)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert!(v.get("error").is_none(), "{method}: {v}");
    v["result"].clone()
}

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
    bulk_update(&c, &url, &token).await;
    let bad = Client::new(&url, "invalid-token", true, Duration::from_secs(20)).unwrap();
    assert_eq!(bad.check_auth().await.unwrap_err().code(), "zabbix_api");
    // A refused token is one error, not one failure per problem.
    let update = ZProblemUpdate {
        acknowledge: true,
        ..Default::default()
    };
    let ids = ["1".to_string(), "2".to_string()];
    let e = bad.update_problems(&ids, &update).await.unwrap_err();
    assert_eq!(e.code(), "zabbix_api", "{e}");
}

/// Real problems: two that allow closing by hand and one that does not.
async fn bulk_update(c: &Client, url: &str, token: &str) {
    let group = rpc(
        url,
        token,
        "hostgroup.create",
        json!({ "name": "Kiitos bulk" }),
    )
    .await;
    let host = rpc(
        url,
        token,
        "host.create",
        json!({ "host": "kiitos-bulk", "groups": [{ "groupid": group["groupids"][0] }] }),
    )
    .await["hostids"][0]
        .as_str()
        .unwrap()
        .to_string();
    let mut items = Vec::new();
    for (key, manual_close) in [("a", 1), ("b", 1), ("c", 0)] {
        // Type 2: trapper; value type 3: unsigned.
        let item = rpc(
            url,
            token,
            "item.create",
            json!({ "name": key, "key_": key, "hostid": host, "type": 2, "value_type": 3 }),
        )
        .await;
        items.push(item["itemids"][0].clone());
        rpc(
            url,
            token,
            "trigger.create",
            json!({ "description": format!("bulk {key}"), "priority": 4, "manual_close": manual_close,
                "expression": format!("last(/kiitos-bulk/{key})=1") }),
        )
        .await;
    }
    // The server accepts values once it has reloaded its configuration.
    let hostids = [host];
    let mut problems = Vec::new();
    for _ in 0..60 {
        tokio::time::sleep(Duration::from_secs(2)).await;
        if problems.len() < 3 {
            let values: Vec<Value> = items
                .iter()
                .map(|i| json!({ "itemid": i, "value": 1 }))
                .collect();
            rpc(url, token, "history.push", json!(values)).await;
        }
        problems = c.problems(&hostids, 0).await.unwrap();
        if problems.len() == 3 {
            break;
        }
    }
    assert_eq!(problems.len(), 3, "{problems:?}");
    let locked = problems.iter().find(|p| p.name == "bulk c").unwrap();
    assert!(!locked.can_close);
    assert_eq!(problems.iter().filter(|p| p.can_close).count(), 2);

    let all: Vec<String> = problems.iter().map(|p| p.eventid.clone()).collect();
    let close = ZProblemUpdate {
        acknowledge: true,
        close: true,
        message: Some("Kiitos integration test".into()),
    };
    let r = c.update_problems(&all, &close).await.unwrap();
    assert_eq!(r.done.len(), 2, "{r:?}");
    assert_eq!(r.failed.len(), 1, "{r:?}");
    assert_eq!(r.failed[0].eventid, locked.eventid);
    println!("Zabbix says: {}", r.failed[0].error);

    let acknowledge = ZProblemUpdate {
        acknowledge: true,
        ..Default::default()
    };
    let r = c
        .update_problems(std::slice::from_ref(&locked.eventid), &acknowledge)
        .await
        .unwrap();
    assert_eq!(r.done.len(), 1, "{r:?}");
    // Closing is done by the server a moment later.
    for _ in 0..30 {
        problems = c.problems(&hostids, 0).await.unwrap();
        if problems.len() == 1 {
            break;
        }
        tokio::time::sleep(Duration::from_secs(1)).await;
    }
    assert_eq!(problems.len(), 1, "{problems:?}");
    assert_eq!(problems[0].name, "bulk c");
    assert!(problems[0].acknowledged);
}
