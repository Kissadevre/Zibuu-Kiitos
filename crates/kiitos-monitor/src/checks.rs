//! Check types and their execution. See docs/modulos/monitoreo.md.

use std::future::Future;
use std::net::IpAddr;
use std::pin::Pin;
use std::sync::Arc;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum CheckStatus {
    Up,
    Down,
    Degraded,
}

impl CheckStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            CheckStatus::Up => "up",
            CheckStatus::Down => "down",
            CheckStatus::Degraded => "degraded",
        }
    }

    pub fn parse(s: &str) -> Self {
        match s {
            "up" => CheckStatus::Up,
            "degraded" => CheckStatus::Degraded,
            _ => CheckStatus::Down,
        }
    }
}

#[derive(Debug, Clone, Serialize, TS)]
#[ts(export)]
pub struct CheckOutcome {
    pub status: CheckStatus,
    pub latency_ms: Option<f64>,
    pub message: String,
}

impl CheckOutcome {
    fn up(latency: Duration, message: impl Into<String>) -> Self {
        Self {
            status: CheckStatus::Up,
            latency_ms: Some(ms(latency)),
            message: message.into(),
        }
    }
    fn degraded(latency: Option<Duration>, message: impl Into<String>) -> Self {
        Self {
            status: CheckStatus::Degraded,
            latency_ms: latency.map(ms),
            message: message.into(),
        }
    }
    fn down(message: impl Into<String>) -> Self {
        Self {
            status: CheckStatus::Down,
            latency_ms: None,
            message: message.into(),
        }
    }
}

fn ms(d: Duration) -> f64 {
    d.as_secs_f64() * 1000.0
}

/// HTTP header for HTTP checks (values may contain tokens: stored as monitor secret).
#[derive(Debug, Clone, Serialize, Deserialize, TS, PartialEq)]
#[ts(export)]
pub struct HttpHeader {
    pub name: String,
    pub value: String,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, TS, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum DbEngine {
    Mysql,
    Postgres,
    Redis,
}

/// Configuration of each check type (stored as JSON in `monitor.config`).
#[derive(Debug, Clone, Serialize, Deserialize, TS, PartialEq)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[ts(export)]
pub enum CheckConfig {
    Ping {
        host: String,
        #[serde(default = "one")]
        count: u32,
        /// Latency above which the check is degraded.
        degraded_ms: Option<f64>,
    },
    Tcp {
        host: String,
        port: u16,
        degraded_ms: Option<f64>,
    },
    Http {
        url: String,
        #[serde(default = "get")]
        method: String,
        #[serde(default)]
        headers: Vec<HttpHeader>,
        body: Option<String>,
        #[serde(default = "yes")]
        follow_redirects: bool,
        #[serde(default = "yes")]
        verify_tls: bool,
        /// Accepted status codes as ranges, e.g. "200-399" or "200,204".
        #[serde(default = "accepted")]
        accepted_status: String,
        keyword: Option<String>,
        #[serde(default)]
        keyword_absent: bool,
        degraded_ms: Option<f64>,
    },
    Dns {
        name: String,
        #[serde(default = "a")]
        record_type: String,
        /// Custom resolver `ip[:port]`; system resolver if empty.
        server: Option<String>,
        expected: Option<String>,
    },
    Tls {
        host: String,
        #[serde(default = "https")]
        port: u16,
        sni: Option<String>,
        #[serde(default = "fourteen")]
        warn_days: u32,
    },
    SshCommand {
        host_id: String,
        command: String,
        #[serde(default)]
        expected_exit: u32,
        expected_output: Option<String>,
    },
    Udp {
        host: String,
        port: u16,
        /// Payload as text; `\xNN` escapes allowed.
        #[serde(default)]
        payload: String,
        expected: Option<String>,
    },
    Snmp {
        host: String,
        #[serde(default = "snmp_port")]
        port: u16,
        /// Community (v2c); filled from the monitor secret when stored.
        #[serde(default)]
        community: String,
        oid: String,
        expected: Option<String>,
    },
    Database {
        engine: DbEngine,
        /// Connection URL without password (e.g. `postgres://user@host:5432/db`).
        url: String,
        /// Password, filled from the monitor secret when stored.
        #[serde(default)]
        password: String,
        query: Option<String>,
    },
}

fn one() -> u32 {
    1
}
fn get() -> String {
    "GET".into()
}
fn yes() -> bool {
    true
}
fn accepted() -> String {
    "200-399".into()
}
fn a() -> String {
    "A".into()
}
fn https() -> u16 {
    443
}
fn fourteen() -> u32 {
    14
}
fn snmp_port() -> u16 {
    161
}

impl CheckConfig {
    pub fn kind(&self) -> &'static str {
        match self {
            CheckConfig::Ping { .. } => "ping",
            CheckConfig::Tcp { .. } => "tcp",
            CheckConfig::Http { .. } => "http",
            CheckConfig::Dns { .. } => "dns",
            CheckConfig::Tls { .. } => "tls",
            CheckConfig::SshCommand { .. } => "ssh_command",
            CheckConfig::Udp { .. } => "udp",
            CheckConfig::Snmp { .. } => "snmp",
            CheckConfig::Database { .. } => "database",
        }
    }

    /// Short human target shown in lists.
    pub fn target(&self) -> String {
        match self {
            CheckConfig::Ping { host, .. } => host.clone(),
            CheckConfig::Tcp { host, port, .. } | CheckConfig::Udp { host, port, .. } => {
                format!("{host}:{port}")
            }
            CheckConfig::Http { url, .. } => url.clone(),
            CheckConfig::Dns {
                name, record_type, ..
            } => format!("{name} {record_type}"),
            CheckConfig::Tls { host, port, .. } => format!("{host}:{port}"),
            CheckConfig::SshCommand { command, .. } => command.clone(),
            CheckConfig::Snmp { host, oid, .. } => format!("{host} {oid}"),
            CheckConfig::Database { url, .. } => url.clone(),
        }
    }

    /// Splits the secret part out (stored encrypted) and blanks it in the config.
    pub fn take_secret(&mut self) -> Option<String> {
        match self {
            CheckConfig::Snmp { community, .. } if !community.is_empty() => {
                Some(std::mem::take(community))
            }
            CheckConfig::Database { password, url, .. } => {
                // A password inside the URL also goes to the vault.
                if let Ok(mut parsed) = reqwest::Url::parse(url)
                    && let Some(p) = parsed.password().map(str::to_string)
                {
                    let _ = parsed.set_password(None);
                    *url = parsed.to_string();
                    if password.is_empty() {
                        *password = percent_decode(&p);
                    }
                }
                (!password.is_empty()).then(|| std::mem::take(password))
            }
            CheckConfig::Http { headers, url, .. } => {
                // `https://user:pass@host` → Basic auth header kept in the vault.
                if let Ok(mut parsed) = reqwest::Url::parse(url)
                    && (!parsed.username().is_empty() || parsed.password().is_some())
                {
                    use base64::Engine;
                    let user = percent_decode(parsed.username());
                    let pass = parsed.password().map(percent_decode).unwrap_or_default();
                    let _ = parsed.set_username("");
                    let _ = parsed.set_password(None);
                    *url = parsed.to_string();
                    let token =
                        base64::engine::general_purpose::STANDARD.encode(format!("{user}:{pass}"));
                    if !headers
                        .iter()
                        .any(|h| h.name.eq_ignore_ascii_case("authorization"))
                    {
                        headers.push(HttpHeader {
                            name: "Authorization".into(),
                            value: format!("Basic {token}"),
                        });
                    }
                }
                if headers.is_empty() {
                    None
                } else {
                    let json = serde_json::to_string(headers).ok();
                    headers.clear();
                    json
                }
            }
            _ => None,
        }
    }

    /// Puts the decrypted secret back before running the check.
    pub fn put_secret(&mut self, secret: &str) {
        match self {
            CheckConfig::Snmp { community, .. } => *community = secret.to_string(),
            CheckConfig::Database { password, .. } => *password = secret.to_string(),
            CheckConfig::Http { headers, .. } => {
                if let Ok(h) = serde_json::from_str(secret) {
                    *headers = h;
                }
            }
            _ => {}
        }
    }
}

type ExecFuture = Pin<Box<dyn Future<Output = Result<(Option<u32>, String), String>> + Send>>;

/// Runs a command on a Kiitos host (provided by the app, which owns SSH).
pub type SshRunner = Arc<dyn Fn(String, String) -> ExecFuture + Send + Sync>;

/// Runs one check with a timeout.
pub async fn run_check(
    cfg: &CheckConfig,
    timeout: Duration,
    ssh: Option<&SshRunner>,
) -> CheckOutcome {
    match tokio::time::timeout(timeout, run_inner(cfg, timeout, ssh)).await {
        Ok(o) => o,
        Err(_) => CheckOutcome::down(kiitos_i18n::t!(
            "check.timeout",
            seconds = timeout.as_secs()
        )),
    }
}

fn latency_status(lat: Duration, degraded_ms: Option<f64>, msg: String) -> CheckOutcome {
    match degraded_ms {
        Some(limit) if ms(lat) > limit => {
            CheckOutcome::degraded(Some(lat), format!("{msg} (lento)"))
        }
        _ => CheckOutcome::up(lat, msg),
    }
}

async fn resolve(host: &str) -> Result<IpAddr, String> {
    if let Ok(ip) = host.trim_matches(['[', ']']).parse() {
        return Ok(ip);
    }
    let mut addrs = tokio::net::lookup_host((host, 0))
        .await
        .map_err(|e| format!("DNS: {e}"))?;
    addrs
        .next()
        .map(|a| a.ip())
        .ok_or_else(|| kiitos_i18n::t!("check.dns_none", host = host))
}

async fn run_inner(cfg: &CheckConfig, timeout: Duration, ssh: Option<&SshRunner>) -> CheckOutcome {
    match cfg {
        CheckConfig::Ping {
            host,
            count,
            degraded_ms,
        } => {
            let ip = match resolve(host).await {
                Ok(ip) => ip,
                Err(e) => return CheckOutcome::down(e),
            };
            match crate::ping::ping(ip, (*count).max(1), timeout).await {
                Ok(r) if r.received == 0 => {
                    CheckOutcome::down(kiitos_i18n::t!("check.ping_none", sent = r.sent))
                }
                Ok(r) => {
                    let loss = 100 * (r.sent - r.received) / r.sent;
                    let msg = kiitos_i18n::t!("check.ping", received = r.received, sent = r.sent);
                    if loss > 0 {
                        CheckOutcome::degraded(
                            Some(r.avg),
                            kiitos_i18n::t!("check.loss", replies = msg, loss = loss),
                        )
                    } else {
                        latency_status(r.avg, *degraded_ms, msg)
                    }
                }
                Err(e) => CheckOutcome::down(e),
            }
        }
        CheckConfig::Tcp {
            host,
            port,
            degraded_ms,
        } => {
            let start = Instant::now();
            match tokio::net::TcpStream::connect((host.as_str(), *port)).await {
                Ok(_) => latency_status(
                    start.elapsed(),
                    *degraded_ms,
                    kiitos_i18n::t!("check.port_open", port = port),
                ),
                Err(e) => {
                    CheckOutcome::down(kiitos_i18n::t!("check.port_error", port = port, error = e))
                }
            }
        }
        CheckConfig::Http { .. } => http(cfg, timeout).await,
        CheckConfig::Dns {
            name,
            record_type,
            server,
            expected,
        } => crate::checks::dns(name, record_type, server.as_deref(), expected.as_deref()).await,
        CheckConfig::Tls {
            host,
            port,
            sni,
            warn_days,
        } => tls(host, *port, sni.as_deref(), *warn_days).await,
        CheckConfig::SshCommand {
            host_id,
            command,
            expected_exit,
            expected_output,
        } => {
            let Some(runner) = ssh else {
                return CheckOutcome::down("SSH no disponible");
            };
            let start = Instant::now();
            match runner(host_id.clone(), command.clone()).await {
                Ok((code, out)) => {
                    let lat = start.elapsed();
                    if code != Some(*expected_exit) {
                        return CheckOutcome::down(kiitos_i18n::t!(
                            "check.exit",
                            code = code.map_or("?".into(), |c| c.to_string()),
                            expected = expected_exit
                        ));
                    }
                    if let Some(want) = expected_output.as_deref().filter(|w| !w.is_empty())
                        && !out.contains(want)
                    {
                        return CheckOutcome::down(kiitos_i18n::t!("check.output", text = want));
                    }
                    CheckOutcome::up(
                        lat,
                        out.lines()
                            .next()
                            .unwrap_or_default()
                            .chars()
                            .take(200)
                            .collect::<String>(),
                    )
                }
                Err(e) => CheckOutcome::down(e),
            }
        }
        CheckConfig::Udp {
            host,
            port,
            payload,
            expected,
        } => udp(host, *port, payload, expected.as_deref()).await,
        CheckConfig::Snmp {
            host,
            port,
            community,
            oid,
            expected,
        } => {
            let start = Instant::now();
            match crate::snmp::get_v2c(host, *port, community, oid, timeout).await {
                Ok(v) => {
                    if let Some(want) = expected.as_deref().filter(|w| !w.is_empty())
                        && !v.contains(want)
                    {
                        return CheckOutcome::down(kiitos_i18n::t!(
                            "check.value",
                            value = v,
                            text = want
                        ));
                    }
                    CheckOutcome::up(start.elapsed(), v)
                }
                Err(e) => CheckOutcome::down(e),
            }
        }
        CheckConfig::Database {
            engine,
            url,
            password,
            query,
        } => db(*engine, url, password, query.as_deref()).await,
    }
}

fn status_accepted(spec: &str, code: u16) -> bool {
    spec.split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .any(|part| match part.split_once('-') {
            Some((a, b)) => match (a.trim().parse::<u16>(), b.trim().parse::<u16>()) {
                (Ok(a), Ok(b)) => (a..=b).contains(&code),
                _ => false,
            },
            None => part.parse::<u16>() == Ok(code),
        })
}

async fn http(cfg: &CheckConfig, timeout: Duration) -> CheckOutcome {
    let CheckConfig::Http {
        url,
        method,
        headers,
        body,
        follow_redirects,
        verify_tls,
        accepted_status,
        keyword,
        keyword_absent,
        degraded_ms,
    } = cfg
    else {
        unreachable!()
    };
    let client = reqwest::Client::builder()
        .timeout(timeout)
        .redirect(if *follow_redirects {
            reqwest::redirect::Policy::limited(10)
        } else {
            reqwest::redirect::Policy::none()
        })
        .tls_danger_accept_invalid_certs(!verify_tls)
        .user_agent(concat!("Kiitos/", env!("CARGO_PKG_VERSION")))
        .build();
    let client = match client {
        Ok(c) => c,
        Err(e) => return CheckOutcome::down(format!("cliente HTTP: {e}")),
    };
    let method = reqwest::Method::from_bytes(method.to_uppercase().as_bytes())
        .unwrap_or(reqwest::Method::GET);
    let mut req = client.request(method, url);
    for h in headers {
        req = req.header(&h.name, &h.value);
    }
    if let Some(b) = body {
        req = req.body(b.clone());
    }
    let start = Instant::now();
    let resp = match req.send().await {
        Ok(r) => r,
        Err(e) => {
            let mut msg = e.to_string();
            let mut src = std::error::Error::source(&e);
            while let Some(s) = src {
                msg = format!("{msg}: {s}");
                src = s.source();
            }
            return CheckOutcome::down(msg);
        }
    };
    let code = resp.status().as_u16();
    let need_body = keyword.as_ref().is_some_and(|k| !k.is_empty());
    let text = if need_body {
        match resp.text().await {
            Ok(t) => t,
            Err(e) => {
                return CheckOutcome::down(format!(
                    "HTTP {code}: cuerpo ilegible ({})",
                    e.without_url()
                ));
            }
        }
    } else {
        String::new()
    };
    let lat = start.elapsed();
    if !status_accepted(accepted_status, code) {
        return CheckOutcome::down(format!("HTTP {code}"));
    }
    if let Some(k) = keyword.as_deref().filter(|k| !k.is_empty()) {
        let found = text.contains(k);
        if found == *keyword_absent {
            return CheckOutcome::down(if *keyword_absent {
                kiitos_i18n::t!("check.http_contains", code = code, text = k)
            } else {
                kiitos_i18n::t!("check.http_missing", code = code, text = k)
            });
        }
    }
    latency_status(lat, *degraded_ms, format!("HTTP {code}"))
}

pub(crate) async fn dns(
    name: &str,
    record_type: &str,
    server: Option<&str>,
    expected: Option<&str>,
) -> CheckOutcome {
    use hickory_resolver::Resolver;
    use hickory_resolver::config::{NameServerConfig, ResolverConfig};
    use hickory_resolver::net::runtime::TokioRuntimeProvider;
    use hickory_resolver::proto::rr::RecordType;
    let rtype: RecordType = match record_type.to_uppercase().parse() {
        Ok(t) => t,
        Err(_) => {
            return CheckOutcome::down(kiitos_i18n::t!("check.record", kind = record_type));
        }
    };
    let resolver = match server.map(str::trim).filter(|s| !s.is_empty()) {
        Some(s) => {
            let addr: std::net::SocketAddr = match s.parse() {
                Ok(a) => a,
                Err(_) => match s.parse::<IpAddr>() {
                    Ok(ip) => std::net::SocketAddr::new(ip, 53),
                    Err(_) => {
                        return CheckOutcome::down(kiitos_i18n::t!("check.resolver", server = s));
                    }
                },
            };
            let mut cfg = ResolverConfig::default();
            let mut ns = NameServerConfig::udp_and_tcp(addr.ip());
            for c in &mut ns.connections {
                c.port = addr.port();
            }
            cfg.add_name_server(ns);
            Resolver::builder_with_config(cfg, TokioRuntimeProvider::default()).build()
        }
        None => match Resolver::builder_tokio() {
            Ok(b) => b.build(),
            Err(e) => return CheckOutcome::down(format!("resolver: {e}")),
        },
    };
    let resolver = match resolver {
        Ok(r) => r,
        Err(e) => return CheckOutcome::down(format!("resolver: {e}")),
    };
    let start = Instant::now();
    match resolver.lookup(name, rtype).await {
        Ok(lookup) => {
            let values: Vec<String> = lookup
                .answers()
                .iter()
                .map(|r| r.data.to_string())
                .collect();
            let lat = start.elapsed();
            if values.is_empty() {
                return CheckOutcome::down(kiitos_i18n::t!("check.no_records"));
            }
            if let Some(want) = expected.filter(|w| !w.is_empty())
                && !values
                    .iter()
                    .any(|v| v.trim_end_matches('.').contains(want.trim_end_matches('.')))
            {
                return CheckOutcome::down(kiitos_i18n::t!(
                    "check.dns_answer",
                    answer = values.join(", "),
                    text = want
                ));
            }
            CheckOutcome::up(lat, values.join(", "))
        }
        Err(e) => CheckOutcome::down(format!("DNS: {e}")),
    }
}

async fn tls(host: &str, port: u16, sni: Option<&str>, warn_days: u32) -> CheckOutcome {
    use rustls::pki_types::ServerName;
    let mut roots = rustls::RootCertStore::empty();
    for cert in rustls_native_certs::load_native_certs().certs {
        let _ = roots.add(cert);
    }
    #[allow(deprecated)]
    let config = rustls::ClientConfig::builder()
        .with_root_certificates(roots)
        .with_no_client_auth();
    let connector = tokio_rustls::TlsConnector::from(Arc::new(config));
    let name = sni.filter(|s| !s.is_empty()).unwrap_or(host).to_string();
    let Ok(server_name) = ServerName::try_from(name.clone()) else {
        return CheckOutcome::down(kiitos_i18n::t!("check.name", name = name));
    };
    let start = Instant::now();
    let tcp = match tokio::net::TcpStream::connect((host, port)).await {
        Ok(t) => t,
        Err(e) => return CheckOutcome::down(kiitos_i18n::t!("check.connection", error = e)),
    };
    let stream = match connector.connect(server_name, tcp).await {
        Ok(s) => s,
        Err(e) => return CheckOutcome::down(kiitos_i18n::t!("check.cert_invalid", error = e)),
    };
    let lat = start.elapsed();
    let (_, conn) = stream.get_ref();
    let Some(cert) = conn.peer_certificates().and_then(|c| c.first()) else {
        return CheckOutcome::down(kiitos_i18n::t!("check.cert_none"));
    };
    match x509_parser::parse_x509_certificate(cert.as_ref()) {
        Ok((_, x)) => {
            let not_after = x.validity().not_after.timestamp();
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX))
                .unwrap_or_default();
            let days = (not_after - now) / 86_400;
            let msg = kiitos_i18n::t!("check.cert_expires", days = days);
            if days < 0 {
                CheckOutcome::down(kiitos_i18n::t!("check.cert_expired"))
            } else if days < i64::from(warn_days) {
                CheckOutcome::degraded(Some(lat), msg)
            } else {
                CheckOutcome::up(lat, msg)
            }
        }
        Err(e) => CheckOutcome::down(format!("certificado ilegible: {e}")),
    }
}

fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%'
            && i + 2 < b.len()
            && let Some(v) = std::str::from_utf8(&b[i + 1..i + 3])
                .ok()
                .and_then(|h| u8::from_str_radix(h, 16).ok())
        {
            out.push(v);
            i += 3;
            continue;
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Decodes `\xNN`, `\n`, `\r`, `\t` escapes.
pub(crate) fn unescape(s: &str) -> Vec<u8> {
    let b = s.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'\\' && i + 1 < b.len() {
            match b[i + 1] {
                b'n' => {
                    out.push(b'\n');
                    i += 2;
                    continue;
                }
                b'r' => {
                    out.push(b'\r');
                    i += 2;
                    continue;
                }
                b't' => {
                    out.push(b'\t');
                    i += 2;
                    continue;
                }
                b'x' if i + 4 <= b.len() => {
                    if let Some(v) = std::str::from_utf8(&b[i + 2..i + 4])
                        .ok()
                        .and_then(|h| u8::from_str_radix(h, 16).ok())
                    {
                        out.push(v);
                        i += 4;
                        continue;
                    }
                }
                _ => {}
            }
        }
        out.push(b[i]);
        i += 1;
    }
    out
}

async fn udp(host: &str, port: u16, payload: &str, expected: Option<&str>) -> CheckOutcome {
    let ip = match resolve(host).await {
        Ok(ip) => ip,
        Err(e) => return CheckOutcome::down(e),
    };
    let bind = if ip.is_ipv4() { "0.0.0.0:0" } else { "[::]:0" };
    let sock = match tokio::net::UdpSocket::bind(bind).await {
        Ok(s) => s,
        Err(e) => return CheckOutcome::down(format!("socket: {e}")),
    };
    if let Err(e) = sock.connect((ip, port)).await {
        return CheckOutcome::down(format!("UDP: {e}"));
    }
    let start = Instant::now();
    if let Err(e) = sock.send(&unescape(payload)).await {
        return CheckOutcome::down(format!("UDP: {e}"));
    }
    let mut buf = vec![0u8; 4096];
    match sock.recv(&mut buf).await {
        Ok(n) => {
            let text = String::from_utf8_lossy(&buf[..n]).into_owned();
            if let Some(want) = expected.filter(|w| !w.is_empty())
                && !text.contains(want)
            {
                return CheckOutcome::down(kiitos_i18n::t!("check.udp_answer", text = want));
            }
            CheckOutcome::up(
                start.elapsed(),
                kiitos_i18n::t!("check.udp_bytes", count = n),
            )
        }
        Err(e) => CheckOutcome::down(kiitos_i18n::t!("check.udp_none", error = e)),
    }
}

async fn db(engine: DbEngine, url: &str, password: &str, query: Option<&str>) -> CheckOutcome {
    let start = Instant::now();
    match engine {
        DbEngine::Redis => {
            let mut info = match redis::IntoConnectionInfo::into_connection_info(url) {
                Ok(i) => i,
                Err(e) => return CheckOutcome::down(kiitos_i18n::t!("check.url", error = e)),
            };
            if !password.is_empty() {
                let settings = info.redis_settings().clone().set_password(password);
                info = info.set_redis_settings(settings);
            }
            let client = match redis::Client::open(info) {
                Ok(c) => c,
                Err(e) => return CheckOutcome::down(format!("redis: {e}")),
            };
            match client.get_multiplexed_async_connection().await {
                Ok(mut c) => match redis::cmd("PING").query_async::<String>(&mut c).await {
                    Ok(p) => CheckOutcome::up(start.elapsed(), p),
                    Err(e) => CheckOutcome::down(format!("redis: {e}")),
                },
                Err(e) => CheckOutcome::down(format!("redis: {e}")),
            }
        }
        DbEngine::Mysql => {
            use sqlx::ConnectOptions;
            let opts = match url.parse::<sqlx::mysql::MySqlConnectOptions>() {
                Ok(o) => o.password(password),
                Err(e) => return CheckOutcome::down(kiitos_i18n::t!("check.url", error = e)),
            };
            match opts.connect().await {
                Ok(mut c) => {
                    let q = query.filter(|q| !q.trim().is_empty()).unwrap_or("SELECT 1");
                    match sqlx::raw_sql(sqlx::AssertSqlSafe(q.to_string()))
                        .execute(&mut c)
                        .await
                    {
                        Ok(_) => CheckOutcome::up(start.elapsed(), "consulta correcta"),
                        Err(e) => CheckOutcome::down(format!("consulta: {e}")),
                    }
                }
                Err(e) => CheckOutcome::down(kiitos_i18n::t!("check.connection", error = e)),
            }
        }
        DbEngine::Postgres => {
            use sqlx::ConnectOptions;
            let opts = match url.parse::<sqlx::postgres::PgConnectOptions>() {
                Ok(o) => o.password(password),
                Err(e) => return CheckOutcome::down(kiitos_i18n::t!("check.url", error = e)),
            };
            match opts.connect().await {
                Ok(mut c) => {
                    let q = query.filter(|q| !q.trim().is_empty()).unwrap_or("SELECT 1");
                    match sqlx::raw_sql(sqlx::AssertSqlSafe(q.to_string()))
                        .execute(&mut c)
                        .await
                    {
                        Ok(_) => CheckOutcome::up(start.elapsed(), "consulta correcta"),
                        Err(e) => CheckOutcome::down(format!("consulta: {e}")),
                    }
                }
                Err(e) => CheckOutcome::down(kiitos_i18n::t!("check.connection", error = e)),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepted_status_ranges() {
        assert!(status_accepted("200-399", 302));
        assert!(!status_accepted("200-399", 404));
        assert!(status_accepted("200, 204,401", 401));
        assert!(!status_accepted("", 200));
    }

    #[test]
    fn secrets_are_split_and_restored() {
        let mut c = CheckConfig::Snmp {
            host: "h".into(),
            port: 161,
            community: "public".into(),
            oid: "1.3".into(),
            expected: None,
        };
        let s = c.take_secret().unwrap();
        assert_eq!(s, "public");
        assert!(
            serde_json::to_string(&c)
                .unwrap()
                .contains("\"community\":\"\"")
        );
        c.put_secret(&s);
        assert_eq!(c.take_secret().as_deref(), Some("public"));
    }

    #[test]
    fn database_url_password_moves_to_secret() {
        let mut c = CheckConfig::Database {
            engine: DbEngine::Postgres,
            url: "postgres://app:p%40ss@db.example.com:5432/app".into(),
            password: String::new(),
            query: None,
        };
        assert_eq!(c.take_secret().as_deref(), Some("p@ss"));
        let json = serde_json::to_string(&c).unwrap();
        assert!(!json.contains("p%40ss") && !json.contains("p@ss"), "{json}");
        assert!(c.target().starts_with("postgres://app@db.example.com"));
    }

    #[test]
    fn http_url_credentials_move_to_secret() {
        let mut c: CheckConfig = serde_json::from_str(
            r#"{"kind":"http","url":"https://ops:s3cr%3At@example.com/health"}"#,
        )
        .unwrap();
        let secret = c.take_secret().unwrap();
        let json = serde_json::to_string(&c).unwrap();
        assert!(!json.contains("s3cr") && !json.contains("ops@"), "{json}");
        assert!(secret.contains("Basic b3BzOnMzY3I6dA=="), "{secret}");
        assert_eq!(c.target(), "https://example.com/health");
    }

    #[test]
    fn config_json_shape() {
        let c: CheckConfig =
            serde_json::from_str(r#"{"kind":"http","url":"https://example.com"}"#).unwrap();
        assert_eq!(c.kind(), "http");
        assert_eq!(c.target(), "https://example.com");
    }

    #[test]
    fn unescape_payload() {
        assert_eq!(unescape(r"a\x00\n"), vec![b'a', 0, b'\n']);
        assert_eq!(unescape("\\x€"), "\\x€".as_bytes().to_vec());
    }

    #[tokio::test]
    async fn tcp_up_and_down() {
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = l.local_addr().unwrap().port();
        let ok = run_check(
            &CheckConfig::Tcp {
                host: "127.0.0.1".into(),
                port,
                degraded_ms: None,
            },
            Duration::from_secs(2),
            None,
        )
        .await;
        assert_eq!(ok.status, CheckStatus::Up);
        drop(l);
        let down = run_check(
            &CheckConfig::Tcp {
                host: "127.0.0.1".into(),
                port,
                degraded_ms: None,
            },
            Duration::from_secs(2),
            None,
        )
        .await;
        assert_eq!(down.status, CheckStatus::Down);
    }

    #[tokio::test]
    async fn http_against_local_server() {
        crate::init_crypto();
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = l.local_addr().unwrap().port();
        tokio::spawn(async move {
            for _ in 0..3 {
                let (mut s, _) = l.accept().await.unwrap();
                let mut buf = [0u8; 1024];
                let _ = s.read(&mut buf).await;
                let _ = s
                    .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 11\r\nConnection: close\r\n\r\nhello world")
                    .await;
            }
        });
        let mk = |keyword: Option<&str>, absent: bool| CheckConfig::Http {
            url: format!("http://127.0.0.1:{port}/"),
            method: "GET".into(),
            headers: vec![],
            body: None,
            follow_redirects: true,
            verify_tls: true,
            accepted_status: "200-299".into(),
            keyword: keyword.map(Into::into),
            keyword_absent: absent,
            degraded_ms: None,
        };
        let t = Duration::from_secs(3);
        assert_eq!(
            run_check(&mk(Some("world"), false), t, None).await.status,
            CheckStatus::Up
        );
        assert_eq!(
            run_check(&mk(Some("nope"), false), t, None).await.status,
            CheckStatus::Down
        );
        assert_eq!(
            run_check(&mk(Some("hello"), true), t, None).await.status,
            CheckStatus::Down
        );
    }

    #[tokio::test]
    async fn ssh_command_runner() {
        let runner: SshRunner =
            Arc::new(|_, cmd| Box::pin(async move { Ok((Some(0), format!("ran {cmd}"))) }));
        let c = CheckConfig::SshCommand {
            host_id: "h".into(),
            command: "systemctl is-active nginx".into(),
            expected_exit: 0,
            expected_output: Some("nginx".into()),
        };
        assert_eq!(
            run_check(&c, Duration::from_secs(1), Some(&runner))
                .await
                .status,
            CheckStatus::Up
        );
        let c2 = CheckConfig::SshCommand {
            host_id: "h".into(),
            command: "x".into(),
            expected_exit: 3,
            expected_output: None,
        };
        assert_eq!(
            run_check(&c2, Duration::from_secs(1), Some(&runner))
                .await
                .status,
            CheckStatus::Down
        );
    }
}
