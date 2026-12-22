//! Parser for OpenSSH client configuration (`~/.ssh/config`).

use serde::Serialize;
use ts_rs::TS;

/// A host found in the config file.
#[derive(Debug, Clone, Default, Serialize, serde::Deserialize, PartialEq, TS)]
#[ts(export)]
pub struct SshConfigHost {
    pub alias: String,
    pub host_name: Option<String>,
    pub port: Option<i64>,
    pub user: Option<String>,
    pub proxy_jump: Option<String>,
    pub identity_files: Vec<String>,
    pub forward_agent: bool,
    /// Whether `ForwardAgent` was set explicitly for this host.
    #[serde(skip)]
    #[ts(skip)]
    pub forward_agent_set: bool,
    pub local_forwards: Vec<String>,
    pub remote_forwards: Vec<String>,
    pub dynamic_forwards: Vec<String>,
}

#[derive(Debug, Clone, Default, Serialize, TS)]
#[ts(export)]
pub struct SshConfigParse {
    pub hosts: Vec<SshConfigHost>,
    /// Patterns with wildcards that were ignored.
    pub ignored_patterns: Vec<String>,
}

fn split_kv(line: &str) -> Option<(String, String)> {
    let line = line.trim();
    if line.is_empty() || line.starts_with('#') {
        return None;
    }
    let i = line.find(|c: char| c == '=' || c.is_whitespace())?;
    let (k, v) = (
        &line[..i],
        line[i + 1..].trim_start_matches(['=', ' ', '\t']),
    );
    let v = v.trim().trim_matches('"').to_string();
    Some((k.to_ascii_lowercase(), v))
}

/// `*` and `?` glob matching (case-insensitive, like OpenSSH host patterns).
fn glob(pattern: &str, text: &str) -> bool {
    let (p, t): (Vec<char>, Vec<char>) = (
        pattern.to_lowercase().chars().collect(),
        text.to_lowercase().chars().collect(),
    );
    let (mut pi, mut ti, mut star, mut mark) = (0, 0, None, 0);
    while ti < t.len() {
        if pi < p.len() && (p[pi] == '?' || p[pi] == t[ti]) {
            pi += 1;
            ti += 1;
        } else if pi < p.len() && p[pi] == '*' {
            star = Some(pi);
            mark = ti;
            pi += 1;
        } else if let Some(sp) = star {
            pi = sp + 1;
            mark += 1;
            ti = mark;
        } else {
            return false;
        }
    }
    while pi < p.len() && p[pi] == '*' {
        pi += 1;
    }
    pi == p.len()
}

/// A `Host` line matches when a positive pattern matches and no negated one does.
fn host_matches(patterns: &[String], alias: &str) -> bool {
    let mut positive = false;
    for p in patterns {
        if let Some(neg) = p.strip_prefix('!') {
            if glob(neg, alias) {
                return false;
            }
        } else if glob(p, alias) {
            positive = true;
        }
    }
    positive
}

struct Block {
    patterns: Vec<String>,
    options: Vec<(String, String)>,
}

/// Parses a config file with OpenSSH semantics: blocks apply in file order
/// to every host they match and the first value obtained wins. Concrete
/// hosts are the patterns without wildcards. `Match` blocks and `Include`
/// are ignored.
pub fn parse(text: &str) -> SshConfigParse {
    let mut out = SshConfigParse::default();
    // Options before the first Host apply to every host.
    let mut blocks = vec![Block {
        patterns: vec!["*".into()],
        options: Vec::new(),
    }];
    let mut in_match = false;
    let mut aliases: Vec<String> = Vec::new();
    for raw in text.lines() {
        let Some((key, value)) = split_kv(raw) else {
            continue;
        };
        match key.as_str() {
            "host" => {
                in_match = false;
                let patterns: Vec<String> = value.split_whitespace().map(str::to_string).collect();
                for p in &patterns {
                    if p.starts_with('!') || p == "*" {
                        continue;
                    }
                    if p.contains(['*', '?']) {
                        out.ignored_patterns.push(p.clone());
                    } else if !aliases.iter().any(|a| a.eq_ignore_ascii_case(p)) {
                        aliases.push(p.clone());
                    }
                }
                blocks.push(Block {
                    patterns,
                    options: Vec::new(),
                });
            }
            "match" => in_match = true,
            _ if in_match => {}
            _ => {
                if let Some(b) = blocks.last_mut() {
                    b.options.push((key, value));
                }
            }
        }
    }
    for alias in aliases {
        let mut h = SshConfigHost {
            alias: alias.clone(),
            ..Default::default()
        };
        for b in blocks.iter().filter(|b| host_matches(&b.patterns, &alias)) {
            for (k, v) in &b.options {
                apply(&mut h, k, v);
            }
        }
        if h.proxy_jump
            .as_deref()
            .is_some_and(|j| j.eq_ignore_ascii_case("none"))
        {
            h.proxy_jump = None;
        }
        out.hosts.push(h);
    }
    out
}

/// Applies one option; scalar options keep the first value obtained.
fn apply(h: &mut SshConfigHost, key: &str, value: &str) {
    match key {
        "hostname" if h.host_name.is_none() => h.host_name = Some(value.to_string()),
        "port" if h.port.is_none() => h.port = value.parse().ok(),
        "user" if h.user.is_none() => h.user = Some(value.to_string()),
        "proxyjump" if h.proxy_jump.is_none() => {
            // `none` is a value too: it blocks later ProxyJump lines.
            h.proxy_jump = Some(value.to_string());
        }
        "identityfile" => h.identity_files.push(value.to_string()),
        "forwardagent" if !h.forward_agent_set => {
            h.forward_agent = value.eq_ignore_ascii_case("yes");
            h.forward_agent_set = true;
        }
        "localforward" => h.local_forwards.push(value.to_string()),
        "remoteforward" => h.remote_forwards.push(value.to_string()),
        "dynamicforward" => h.dynamic_forwards.push(value.to_string()),
        _ => {}
    }
}

/// Parsed `LocalForward`/`RemoteForward` spec: `[bind:]port host:hostport`.
pub fn parse_forward(spec: &str) -> Option<(String, i64, String, i64)> {
    let mut parts = spec.split_whitespace();
    let listen = parts.next()?;
    let target = parts.next()?;
    let (bind, port) = match listen.rsplit_once(':') {
        Some((b, p)) => (b.trim_matches(['[', ']']).to_string(), p.parse().ok()?),
        None => ("127.0.0.1".to_string(), listen.parse().ok()?),
    };
    let (th, tp) = target.rsplit_once(':')?;
    Some((
        bind,
        port,
        th.trim_matches(['[', ']']).to_string(),
        tp.parse().ok()?,
    ))
}

/// Parsed `DynamicForward` spec: `[bind:]port`.
pub fn parse_dynamic(spec: &str) -> Option<(String, i64)> {
    match spec.trim().rsplit_once(':') {
        Some((b, p)) => Some((b.trim_matches(['[', ']']).to_string(), p.parse().ok()?)),
        None => Some(("127.0.0.1".to_string(), spec.trim().parse().ok()?)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"
# comment

Host web-01 web-02
    HostName 10.0.1.10
    Port 2222
    IdentityFile ~/.ssh/id_ed25519
    ForwardAgent yes
    LocalForward 5433 db.internal:5432

Host db
    ForwardAgent no
    HostName=10.0.2.20
    User postgres
    ProxyJump bastion
    DynamicForward 1080

Host *.internal
    User nobody

Match host foo
    User ignored

Host *
    User default
    ForwardAgent yes
    ServerAliveInterval 30
"#;

    #[test]
    fn first_obtained_value_wins_like_openssh() {
        let r = parse(
            "Host *\n  User alice\n\nHost production\n  User bob\n  HostName prod.example.com\n\nHost prod*\n  Port 2200\n\nHost !production *\n  Port 22\n",
        );
        let p = r.hosts.iter().find(|h| h.alias == "production").unwrap();
        assert_eq!(p.user.as_deref(), Some("alice"));
        assert_eq!(p.port, Some(2200));
        assert!(glob("web-*", "WEB-01") && !glob("web-?", "web-10"));
        assert!(!host_matches(&["*".into(), "!db".into()], "db"));
    }

    #[test]
    fn parses_hosts_and_defaults() {
        let r = parse(SAMPLE);
        assert_eq!(r.hosts.len(), 3);
        assert_eq!(r.ignored_patterns, vec!["*.internal".to_string()]);
        let w = &r.hosts[0];
        assert_eq!(w.alias, "web-01");
        assert_eq!(w.host_name.as_deref(), Some("10.0.1.10"));
        assert_eq!(w.port, Some(2222));
        assert_eq!(w.user.as_deref(), Some("default"));
        assert!(w.forward_agent);
        assert_eq!(w.identity_files, vec!["~/.ssh/id_ed25519".to_string()]);
        assert_eq!(r.hosts[1].host_name.as_deref(), Some("10.0.1.10"));
        let db = &r.hosts[2];
        assert_eq!(db.user.as_deref(), Some("postgres"));
        assert!(!db.forward_agent, "explicit ForwardAgent no must win");
        assert_eq!(db.proxy_jump.as_deref(), Some("bastion"));
        assert_eq!(
            parse_forward(&w.local_forwards[0]),
            Some(("127.0.0.1".into(), 5433, "db.internal".into(), 5432))
        );
        assert_eq!(
            parse_dynamic(&db.dynamic_forwards[0]),
            Some(("127.0.0.1".into(), 1080))
        );
    }
}
