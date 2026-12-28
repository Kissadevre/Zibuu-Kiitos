//! Zabbix 7.0+ JSON-RPC client (API token with `Authorization: Bearer`).
//! See docs/modulos/zabbix.md.

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use ts_rs::TS;

#[derive(Debug, thiserror::Error)]
pub enum ZabbixError {
    #[error("http: {0}")]
    Http(String),
    /// The web server answered with an HTTP error instead of JSON-RPC
    /// (for example a proxy rule that blocks `api_jsonrpc.php`).
    #[error("HTTP {0}: the web server did not let the request reach the Zabbix API")]
    Status(String),
    #[error("zabbix {code}: {message} {data}")]
    Api {
        code: i64,
        message: String,
        data: String,
    },
    #[error("unexpected response: {0}")]
    Decode(String),
    #[error("unsupported Zabbix version {0} (7.0 or later required)")]
    Version(String),
}

impl ZabbixError {
    pub fn code(&self) -> &'static str {
        match self {
            ZabbixError::Http(_) => "zabbix_http",
            ZabbixError::Status(_) => "zabbix_status",
            ZabbixError::Api { .. } => "zabbix_api",
            ZabbixError::Decode(_) => "zabbix_decode",
            ZabbixError::Version(_) => "zabbix_version",
        }
    }
}

pub type Result<T> = std::result::Result<T, ZabbixError>;

pub struct Client {
    http: reqwest::Client,
    endpoint: String,
    token: String,
    id: AtomicU64,
}

/// Normalizes the URL: accepts the frontend URL or the full `api_jsonrpc.php`.
pub fn endpoint(url: &str) -> String {
    let u = url.trim().trim_end_matches('/');
    if u.ends_with("api_jsonrpc.php") {
        u.to_string()
    } else {
        format!("{u}/api_jsonrpc.php")
    }
}

/// Zabbix numbers often come as strings.
fn num<T: std::str::FromStr + Default>(v: &Value) -> T {
    match v {
        Value::String(s) => s.parse().unwrap_or_default(),
        Value::Number(n) => n.to_string().parse().unwrap_or_default(),
        _ => T::default(),
    }
}

fn s(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Null => String::new(),
        other => other.to_string(),
    }
}

#[derive(Debug, Clone, Serialize, TS)]
#[ts(export)]
pub struct ZHost {
    pub hostid: String,
    pub host: String,
    pub name: String,
    /// 0 = monitored, 1 = disabled.
    pub status: i64,
    pub groups: Vec<String>,
    pub addresses: Vec<String>,
}

#[derive(Debug, Clone, Serialize, TS)]
#[ts(export)]
pub struct ZProblem {
    pub eventid: String,
    pub objectid: String,
    pub name: String,
    /// 0 not classified … 5 disaster.
    pub severity: i64,
    pub clock: i64,
    pub acknowledged: bool,
    pub suppressed: bool,
    /// Whether its trigger allows closing the problem by hand.
    pub can_close: bool,
    pub opdata: String,
    pub hosts: Vec<ZProblemHost>,
}

#[derive(Debug, Clone, Serialize, TS)]
#[ts(export)]
pub struct ZProblemHost {
    pub hostid: String,
    pub name: String,
}

/// What to do with a set of problems.
#[derive(Debug, Clone, Default, Deserialize, TS)]
#[ts(export)]
pub struct ZProblemUpdate {
    pub acknowledge: bool,
    pub close: bool,
    pub message: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, TS)]
#[ts(export)]
pub struct ZUpdateResult {
    /// Event ids Zabbix accepted. Closing finishes in the background there.
    pub done: Vec<String>,
    pub failed: Vec<ZUpdateFailure>,
}

#[derive(Debug, Clone, Serialize, TS)]
#[ts(export)]
pub struct ZUpdateFailure {
    pub eventid: String,
    pub error: String,
}

#[derive(Debug, Clone, Serialize, TS)]
#[ts(export)]
pub struct ZItem {
    pub itemid: String,
    pub hostid: String,
    pub name: String,
    pub key: String,
    pub lastvalue: String,
    pub lastclock: i64,
    pub units: String,
    /// 0 float, 1 char, 2 log, 3 unsigned, 4 text.
    pub value_type: i64,
}

#[derive(Debug, Clone, Serialize, TS)]
#[ts(export)]
pub struct ZPoint {
    pub clock: i64,
    pub value: f64,
    /// Trends only.
    pub min: Option<f64>,
    pub max: Option<f64>,
}

/// Events sent in one `event.acknowledge` call.
const UPDATE_BATCH: usize = 200;

/// Whether an error may be due to some of the events of a request. The API
/// uses the same codes for a rejected token or a role that cannot call the
/// method, where splitting the request is pointless: only the text differs
/// (`CApiService` and `CUser` of Zabbix; the API does not translate it).
fn about_events(e: &ZabbixError) -> bool {
    let ZabbixError::Api { data, .. } = e else {
        return false;
    };
    ![
        "Not authorized",
        "Session terminated",
        "No permissions to call",
    ]
    .iter()
    .any(|t| data.starts_with(t))
}

#[derive(Debug, Clone, Deserialize)]
struct RpcError {
    code: i64,
    message: String,
    #[serde(default)]
    data: String,
}

impl Client {
    pub fn new(url: &str, token: &str, verify_tls: bool, timeout: Duration) -> Result<Self> {
        let http = reqwest::Client::builder()
            .timeout(timeout)
            .tls_danger_accept_invalid_certs(!verify_tls)
            .user_agent(concat!("Kiitos/", env!("CARGO_PKG_VERSION")))
            .build()
            .map_err(|e| ZabbixError::Http(e.to_string()))?;
        Ok(Self {
            http,
            endpoint: endpoint(url),
            token: token.to_string(),
            id: AtomicU64::new(1),
        })
    }

    async fn call<T: DeserializeOwned>(
        &self,
        method: &str,
        params: Value,
        auth: bool,
    ) -> Result<T> {
        let body = json!({ "jsonrpc": "2.0", "method": method, "params": params, "id": self.id.fetch_add(1, Ordering::Relaxed) });
        let mut req = self
            .http
            .post(&self.endpoint)
            .header("content-type", "application/json-rpc")
            .json(&body);
        if auth {
            req = req.bearer_auth(&self.token);
        }
        let resp = req
            .send()
            .await
            .map_err(|e| ZabbixError::Http(e.to_string()))?;
        let status = resp.status();
        let bytes = resp
            .bytes()
            .await
            .map_err(|e| ZabbixError::Http(format!("HTTP {status}: {e}")))?;
        // Zabbix answers JSON-RPC (also inside some HTTP errors); anything else
        // comes from the web server or proxy in front of it.
        let v: Value = match serde_json::from_slice::<Value>(&bytes) {
            Ok(v) if v.get("error").is_some() || v.get("result").is_some() => v,
            _ if !status.is_success() => return Err(ZabbixError::Status(status.to_string())),
            _ => {
                return Err(ZabbixError::Decode(
                    "the URL did not answer as the Zabbix API".into(),
                ));
            }
        };
        if let Some(err) = v.get("error") {
            let e: RpcError = serde_json::from_value(err.clone())
                .map_err(|e| ZabbixError::Decode(e.to_string()))?;
            return Err(ZabbixError::Api {
                code: e.code,
                message: e.message,
                data: e.data,
            });
        }
        let result = v
            .get("result")
            .cloned()
            .ok_or_else(|| ZabbixError::Decode("missing result".into()))?;
        serde_json::from_value(result).map_err(|e| ZabbixError::Decode(e.to_string()))
    }

    /// API version (no authentication); fails below 7.0.
    pub async fn version(&self) -> Result<String> {
        let v: String = self.call("apiinfo.version", json!({}), false).await?;
        let major: u32 = v
            .split('.')
            .next()
            .and_then(|m| m.parse().ok())
            .unwrap_or(0);
        if major < 7 {
            return Err(ZabbixError::Version(v));
        }
        Ok(v)
    }

    /// Verifies the token with a cheap authenticated call.
    pub async fn check_auth(&self) -> Result<()> {
        let _: Value = self
            .call(
                "host.get",
                json!({ "output": ["hostid"], "limit": 1 }),
                true,
            )
            .await?;
        Ok(())
    }

    pub async fn hosts(&self) -> Result<Vec<ZHost>> {
        let raw: Vec<Value> = self
            .call(
                "host.get",
                json!({
                    "output": ["hostid", "host", "name", "status"],
                    "selectHostGroups": ["name"],
                    "selectInterfaces": ["ip", "dns", "useip"],
                    "sortfield": "name"
                }),
                true,
            )
            .await?;
        Ok(raw
            .iter()
            .map(|h| ZHost {
                hostid: s(&h["hostid"]),
                host: s(&h["host"]),
                name: s(&h["name"]),
                status: num(&h["status"]),
                groups: h["hostgroups"]
                    .as_array()
                    .map(|a| a.iter().map(|g| s(&g["name"])).collect())
                    .unwrap_or_default(),
                addresses: h["interfaces"]
                    .as_array()
                    .map(|a| {
                        a.iter()
                            .flat_map(|i| [s(&i["ip"]), s(&i["dns"])])
                            .filter(|x| !x.is_empty())
                            .collect()
                    })
                    .unwrap_or_default(),
            })
            .collect())
    }

    /// Active problems, newest first; `hostids` filters when not empty.
    pub async fn problems(&self, hostids: &[String], min_severity: i64) -> Result<Vec<ZProblem>> {
        let mut params = json!({
            "output": ["eventid", "objectid", "name", "severity", "clock", "acknowledged", "suppressed", "opdata"],
            "recent": false,
            "sortfield": ["eventid"],
            "sortorder": "DESC",
            "severities": (min_severity.clamp(0, 5)..=5).collect::<Vec<_>>(),
        });
        if !hostids.is_empty() {
            params["hostids"] = json!(hostids);
        }
        let raw: Vec<Value> = self.call("problem.get", params, true).await?;
        // problem.get has no host list: resolve trigger → hosts.
        let trigger_ids: Vec<String> = raw.iter().map(|p| s(&p["objectid"])).collect();
        let mut hosts_by_trigger: std::collections::HashMap<String, Vec<ZProblemHost>> =
            Default::default();
        let mut closable = std::collections::HashSet::new();
        if !trigger_ids.is_empty() {
            let triggers: Vec<Value> = self
                .call(
                    "trigger.get",
                    json!({ "output": ["triggerid", "manual_close"], "triggerids": trigger_ids, "selectHosts": ["hostid", "name"] }),
                    true,
                )
                .await?;
            for t in triggers {
                let hosts = t["hosts"]
                    .as_array()
                    .map(|a| {
                        a.iter()
                            .map(|h| ZProblemHost {
                                hostid: s(&h["hostid"]),
                                name: s(&h["name"]),
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                if s(&t["manual_close"]) == "1" {
                    closable.insert(s(&t["triggerid"]));
                }
                hosts_by_trigger.insert(s(&t["triggerid"]), hosts);
            }
        }
        Ok(raw
            .iter()
            .map(|p| ZProblem {
                eventid: s(&p["eventid"]),
                objectid: s(&p["objectid"]),
                name: s(&p["name"]),
                severity: num(&p["severity"]),
                clock: num(&p["clock"]),
                acknowledged: s(&p["acknowledged"]) == "1",
                suppressed: s(&p["suppressed"]) == "1",
                can_close: closable.contains(&s(&p["objectid"])),
                opdata: s(&p["opdata"]),
                hosts: hosts_by_trigger
                    .get(&s(&p["objectid"]))
                    .cloned()
                    .unwrap_or_default(),
            })
            .collect())
    }

    /// Closes and/or acknowledges problems, with an optional message.
    ///
    /// Zabbix rejects a whole request when one event is not valid (already
    /// resolved, no permission, closing not allowed), without changing any.
    /// Rejected groups are split until the culprits are found, so the rest go
    /// through. Errors that are not about the events (network, token, role)
    /// stop the work: what was not sent is reported as failed.
    pub async fn update_problems(
        &self,
        eventids: &[String],
        update: &ZProblemUpdate,
    ) -> Result<ZUpdateResult> {
        let message = update.message.as_deref().map(str::trim).unwrap_or_default();
        // Bitmask of event.acknowledge: 1 close, 2 acknowledge, 4 message.
        let action = i64::from(update.close)
            | (i64::from(update.acknowledge) << 1)
            | (i64::from(!message.is_empty()) << 2);
        let mut out = ZUpdateResult::default();
        if action == 0 {
            return Ok(out);
        }
        let mut seen = std::collections::HashSet::new();
        let ids: Vec<&String> = eventids.iter().filter(|id| seen.insert(*id)).collect();
        // Last in, first out: chunks reversed to keep the given order.
        let mut pending: Vec<&[&String]> = ids.chunks(UPDATE_BATCH).rev().collect();
        while let Some(batch) = pending.pop() {
            let mut params = json!({ "eventids": batch, "action": action });
            if !message.is_empty() {
                params["message"] = json!(message);
            }
            match self.call::<Value>("event.acknowledge", params, true).await {
                Ok(_) => out.done.extend(batch.iter().map(ToString::to_string)),
                Err(e) if batch.len() > 1 && about_events(&e) => {
                    let (a, b) = batch.split_at(batch.len() / 2);
                    pending.push(b);
                    pending.push(a);
                }
                Err(e) => {
                    let fatal = !about_events(&e);
                    if fatal && out.done.is_empty() && out.failed.is_empty() {
                        return Err(e);
                    }
                    let error = e.to_string();
                    let rest = if fatal {
                        std::mem::take(&mut pending)
                    } else {
                        Vec::new()
                    };
                    out.failed
                        .extend(
                            batch
                                .iter()
                                .chain(rest.into_iter().rev().flatten())
                                .map(|id| ZUpdateFailure {
                                    eventid: id.to_string(),
                                    error: error.clone(),
                                }),
                        );
                }
            }
        }
        Ok(out)
    }

    pub async fn items(&self, hostid: &str, search: Option<&str>) -> Result<Vec<ZItem>> {
        let mut params = json!({
            "output": ["itemid", "hostid", "name", "key_", "lastvalue", "lastclock", "units", "value_type"],
            "hostids": [hostid],
            "filter": { "status": 0 },
            "sortfield": "name",
            "limit": 500
        });
        if let Some(q) = search.filter(|q| !q.is_empty()) {
            params["search"] = json!({ "name": q });
        }
        let raw: Vec<Value> = self.call("item.get", params, true).await?;
        Ok(raw
            .iter()
            .map(|i| ZItem {
                itemid: s(&i["itemid"]),
                hostid: s(&i["hostid"]),
                name: s(&i["name"]),
                key: s(&i["key_"]),
                lastvalue: s(&i["lastvalue"]),
                lastclock: num(&i["lastclock"]),
                units: s(&i["units"]),
                value_type: num(&i["value_type"]),
            })
            .collect())
    }

    /// Raw history for short ranges.
    pub async fn history(
        &self,
        itemid: &str,
        value_type: i64,
        from: i64,
        to: i64,
    ) -> Result<Vec<ZPoint>> {
        let raw: Vec<Value> = self
            .call(
                "history.get",
                json!({
                    "output": "extend", "history": value_type, "itemids": [itemid],
                    "time_from": from, "time_till": to, "sortfield": "clock", "sortorder": "ASC", "limit": 10000
                }),
                true,
            )
            .await?;
        Ok(raw
            .iter()
            .map(|p| ZPoint {
                clock: num(&p["clock"]),
                value: num(&p["value"]),
                min: None,
                max: None,
            })
            .collect())
    }

    /// Hourly trends for long ranges (numeric items only).
    pub async fn trends(&self, itemid: &str, from: i64, to: i64) -> Result<Vec<ZPoint>> {
        let raw: Vec<Value> = self
            .call(
                "trend.get",
                json!({
                    "output": ["clock", "value_avg", "value_min", "value_max"], "itemids": [itemid],
                    "time_from": from, "time_till": to, "limit": 10000
                }),
                true,
            )
            .await?;
        let mut pts: Vec<ZPoint> = raw
            .iter()
            .map(|p| ZPoint {
                clock: num(&p["clock"]),
                value: num(&p["value_avg"]),
                min: Some(num(&p["value_min"])),
                max: Some(num(&p["value_max"])),
            })
            .collect();
        pts.sort_by_key(|p| p.clock);
        Ok(pts)
    }

    /// History for ranges up to 24 h, trends beyond (numeric only).
    pub async fn series(&self, item: &ZItem, from: i64, to: i64) -> Result<Vec<ZPoint>> {
        if !matches!(item.value_type, 0 | 3) {
            return Ok(Vec::new());
        }
        if to - from <= 86_400 {
            self.history(&item.itemid, item.value_type, from, to).await
        } else {
            self.trends(&item.itemid, from, to).await
        }
    }
}

/// Finds the Zabbix host matching a Kiitos host by address or name.
pub fn auto_match<'a>(hosts: &'a [ZHost], name: &str, address: &str) -> Option<&'a ZHost> {
    let (name, address) = (name.to_lowercase(), address.to_lowercase());
    hosts
        .iter()
        .find(|h| h.addresses.iter().any(|a| a.to_lowercase() == address))
        .or_else(|| {
            hosts
                .iter()
                .find(|h| h.host.to_lowercase() == name || h.name.to_lowercase() == name)
        })
        .or_else(|| hosts.iter().find(|h| h.host.to_lowercase() == address))
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    /// Tiny fake Zabbix: answers by JSON-RPC method and records auth headers.
    async fn fake() -> (String, tokio::task::JoinHandle<Vec<String>>) {
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}/zabbix", l.local_addr().unwrap());
        let h = tokio::spawn(async move {
            let mut seen = Vec::new();
            for _ in 0..7 {
                let (mut s, _) = l.accept().await.unwrap();
                let mut buf = vec![0u8; 65536];
                let mut n = 0;
                loop {
                    n += s.read(&mut buf[n..]).await.unwrap();
                    let text = String::from_utf8_lossy(&buf[..n]).to_string();
                    if let Some(i) = text.find("\r\n\r\n") {
                        let len: usize = text
                            .lines()
                            .find_map(|l| {
                                l.to_lowercase()
                                    .strip_prefix("content-length:")
                                    .map(|v| v.trim().parse().unwrap())
                            })
                            .unwrap_or(0);
                        if n >= i + 4 + len {
                            break;
                        }
                    }
                }
                let text = String::from_utf8_lossy(&buf[..n]).to_string();
                let auth = text
                    .lines()
                    .find(|l| l.to_lowercase().starts_with("authorization:"))
                    .unwrap_or("")
                    .to_string();
                seen.push(auth.clone());
                let body: Value =
                    serde_json::from_str(&text[text.find("\r\n\r\n").unwrap() + 4..]).unwrap();
                let result = match body["method"].as_str().unwrap() {
                    "apiinfo.version" => json!("7.0.32"),
                    "host.get" => {
                        json!([{ "hostid": "10084", "host": "web-01", "name": "web-01", "status": "0",
                        "hostgroups": [{ "name": "Linux servers" }], "interfaces": [{ "ip": "10.0.1.10", "dns": "", "useip": "1" }] }])
                    }
                    "problem.get" => {
                        json!([{ "eventid": "55", "objectid": "900", "name": "CPU alta", "severity": "4",
                        "clock": "1766300000", "acknowledged": "0", "suppressed": "0", "opdata": "92 %" }])
                    }
                    "trigger.get" => {
                        json!([{ "triggerid": "900", "manual_close": "1", "hosts": [{ "hostid": "10084", "name": "web-01" }] }])
                    }
                    "event.acknowledge" => json!({ "eventids": ["55"] }),
                    "item.get" => {
                        json!([{ "itemid": "1", "hostid": "10084", "name": "CPU", "key_": "system.cpu.util",
                        "lastvalue": "12.5", "lastclock": "1766300000", "units": "%", "value_type": "0" }])
                    }
                    "history.get" => {
                        json!([{ "clock": "1", "value": "1.5" }, { "clock": "2", "value": "2.5" }])
                    }
                    _ => json!(null),
                };
                let resp = if auth.contains("bad") {
                    json!({ "jsonrpc": "2.0", "error": { "code": -32602, "message": "Invalid params.", "data": "Not authorized." }, "id": 1 })
                } else {
                    json!({ "jsonrpc": "2.0", "result": result, "id": 1 })
                };
                let b = resp.to_string();
                let _ = s
                    .write_all(format!("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{b}", b.len()).as_bytes())
                    .await;
            }
            seen
        });
        (url, h)
    }

    #[tokio::test]
    async fn client_flow_against_fake_server() {
        kiitos_monitor::init_crypto();
        let (url, server) = fake().await;
        let c = Client::new(&url, "tok", true, Duration::from_secs(5)).unwrap();
        assert_eq!(c.version().await.unwrap(), "7.0.32");
        let hosts = c.hosts().await.unwrap();
        assert_eq!(hosts[0].groups, vec!["Linux servers".to_string()]);
        assert_eq!(
            auto_match(&hosts, "otro", "10.0.1.10").unwrap().hostid,
            "10084"
        );
        let p = c.problems(&[], 2).await.unwrap();
        assert_eq!((p[0].severity, p[0].hosts[0].name.as_str()), (4, "web-01"));
        assert!(p[0].can_close);
        let update = ZProblemUpdate {
            acknowledge: true,
            close: true,
            message: Some(" revisando ".into()),
        };
        let r = c.update_problems(&["55".into()], &update).await.unwrap();
        assert_eq!((r.done.len(), r.failed.len()), (1, 0));
        let items = c.items("10084", None).await.unwrap();
        let pts = c.series(&items[0], 0, 3600).await.unwrap();
        assert_eq!(pts.len(), 2);
        let seen = server.await.unwrap();
        assert!(seen[0].is_empty(), "apiinfo.version must not send auth");
        assert!(seen[1].contains("Bearer tok"));
    }

    /// Like Zabbix: one bad event rejects the whole request. Returns the url
    /// and the accepted requests as (action, message, events).
    type Accepted = std::sync::Arc<std::sync::Mutex<Vec<(i64, String, Vec<String>)>>>;
    async fn fake_ack(
        bad: fn(&str) -> Option<&'static str>,
        break_after: usize,
    ) -> (String, Accepted) {
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", l.local_addr().unwrap());
        let accepted = Accepted::default();
        let log = accepted.clone();
        tokio::spawn(async move {
            for n in 0..=usize::MAX {
                let (mut s, _) = l.accept().await.unwrap();
                let mut text = String::new();
                let mut buf = vec![0u8; 65536];
                let body: Value = loop {
                    let n = s.read(&mut buf).await.unwrap();
                    text.push_str(&String::from_utf8_lossy(&buf[..n]));
                    if let Some(i) = text.find("\r\n\r\n")
                        && let Ok(v) = serde_json::from_str(&text[i + 4..])
                    {
                        break v;
                    }
                };
                let p = &body["params"];
                let ids: Vec<String> = serde_json::from_value(p["eventids"].clone()).unwrap();
                let (status, resp) = if n >= break_after {
                    ("502 Bad Gateway", "<html>".to_string())
                } else if let Some(why) = ids.iter().find_map(|i| bad(i)) {
                    let e = json!({ "code": -32500, "message": "Application error.", "data": why });
                    (
                        "200 OK",
                        json!({ "jsonrpc": "2.0", "error": e, "id": 1 }).to_string(),
                    )
                } else {
                    log.lock().unwrap().push((
                        p["action"].as_i64().unwrap(),
                        p["message"].as_str().unwrap_or("").into(),
                        ids.clone(),
                    ));
                    (
                        "200 OK",
                        json!({ "jsonrpc": "2.0", "result": { "eventids": ids }, "id": 1 })
                            .to_string(),
                    )
                };
                let _ = s.write_all(format!("HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{resp}", resp.len()).as_bytes()).await;
            }
        });
        (url, accepted)
    }

    const LOCKED: &str = "Cannot close problem: trigger does not allow manual closing.";

    fn ids(n: usize) -> Vec<String> {
        (0..n).map(|i| i.to_string()).collect()
    }

    #[tokio::test]
    async fn bulk_update_isolates_the_rejected_events() {
        kiitos_monitor::init_crypto();
        let (url, accepted) =
            fake_ack(|i| (i == "3" || i == "250").then_some(LOCKED), usize::MAX).await;
        let c = Client::new(&url, "tok", true, Duration::from_secs(5)).unwrap();
        let close = ZProblemUpdate {
            close: true,
            ..Default::default()
        };
        let mut given = ids(260);
        given.push("7".into()); // Repeated: sent once.
        let r = c.update_problems(&given, &close).await.unwrap();
        assert_eq!(r.done.len(), 258);
        let failed: Vec<&str> = r.failed.iter().map(|f| f.eventid.as_str()).collect();
        assert_eq!(failed, ["3", "250"]);
        assert!(r.failed[0].error.contains("manual closing"));
        let sent: usize = accepted.lock().unwrap().iter().map(|a| a.2.len()).sum();
        assert_eq!(sent, 258);
        assert!(
            accepted
                .lock()
                .unwrap()
                .iter()
                .all(|a| a.0 == 1 && a.2.len() <= 200)
        );

        // Nothing to do: nothing sent.
        let none = c.update_problems(&given, &ZProblemUpdate::default()).await;
        assert!(none.unwrap().done.is_empty());
    }

    #[tokio::test]
    async fn bulk_update_stops_on_refusals_and_broken_servers() {
        kiitos_monitor::init_crypto();
        let update = ZProblemUpdate {
            acknowledge: true,
            close: true,
            message: Some("listo".into()),
        };
        // Token or role refused: an error, without trying every event.
        for why in [
            "Not authorized.",
            "No permissions to call \"event.acknowledge\".",
        ] {
            let e = ZabbixError::Api {
                code: -32602,
                message: "Invalid params.".into(),
                data: why.into(),
            };
            assert!(!about_events(&e), "{why}");
        }
        let (url, _) = fake_ack(|_| Some("Not authorized."), 1).await;
        let c = Client::new(&url, "tok", true, Duration::from_secs(5)).unwrap();
        let e = c.update_problems(&ids(500), &update).await.unwrap_err();
        assert_eq!(e.code(), "zabbix_api"); // The second call would be a 502.
        // Many equal rejections do not hide the valid ones after them.
        let (url, _) = fake_ack(
            |i| (i.parse::<usize>().unwrap() < 60).then_some(LOCKED),
            usize::MAX,
        )
        .await;
        let c = Client::new(&url, "tok", true, Duration::from_secs(5)).unwrap();
        let r = c.update_problems(&ids(100), &update).await.unwrap();
        assert_eq!((r.done.len(), r.failed.len()), (40, 60));
        // The server breaks halfway: what went through is kept.
        let (url, accepted) = fake_ack(|_| None, 1).await;
        let c = Client::new(&url, "tok", true, Duration::from_secs(5)).unwrap();
        let r = c.update_problems(&ids(500), &update).await.unwrap();
        assert_eq!((r.done.len(), r.failed.len()), (200, 300));
        assert_eq!(accepted.lock().unwrap()[0].0, 7);
        assert_eq!(accepted.lock().unwrap()[0].1, "listo");
        // Broken from the start: an error.
        assert!(c.update_problems(&ids(2), &update).await.is_err());
    }

    #[tokio::test]
    async fn api_errors_are_reported() {
        kiitos_monitor::init_crypto();
        let (url, _server) = fake().await;
        let c = Client::new(&url, "bad", true, Duration::from_secs(5)).unwrap();
        let _ = c.version().await;
        let err = c.check_auth().await.unwrap_err();
        assert_eq!(err.code(), "zabbix_api");
        assert!(err.to_string().contains("Not authorized"));
    }

    /// A web server that answers every request with `status` and an HTML body.
    async fn html_server(status: &'static str) -> String {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            while let Ok((mut s, _)) = listener.accept().await {
                let mut buf = [0u8; 4096];
                let _ = s.read(&mut buf).await;
                let body = "<html><body><h1>blocked</h1></body></html>";
                let resp = format!(
                    "HTTP/1.1 {status}\r\ncontent-type: text/html\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = s.write_all(resp.as_bytes()).await;
            }
        });
        format!("http://{addr}")
    }

    #[tokio::test]
    async fn web_server_errors_are_reported_as_such() {
        kiitos_monitor::init_crypto();
        let blocked = Client::new(
            &html_server("403 Forbidden").await,
            "t",
            true,
            Duration::from_secs(5),
        )
        .unwrap();
        let e = blocked.version().await.unwrap_err();
        assert_eq!(e.code(), "zabbix_status", "{e}");
        assert!(e.to_string().contains("403"), "{e}");
        let not_api = Client::new(
            &html_server("200 OK").await,
            "t",
            true,
            Duration::from_secs(5),
        )
        .unwrap();
        assert_eq!(not_api.version().await.unwrap_err().code(), "zabbix_decode");
    }

    #[test]
    fn endpoint_normalization() {
        assert_eq!(
            endpoint("https://z.example.com/zabbix/"),
            "https://z.example.com/zabbix/api_jsonrpc.php"
        );
        assert_eq!(
            endpoint("https://z/api_jsonrpc.php"),
            "https://z/api_jsonrpc.php"
        );
    }
}
