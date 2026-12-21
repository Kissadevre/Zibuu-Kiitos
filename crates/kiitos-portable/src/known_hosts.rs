//! Parser for OpenSSH `known_hosts`.

/// A plain (non-hashed) entry: `(host:port, key_type, fingerprint, public_key)`.
pub type KnownEntry = (String, String, String, String);

#[derive(Debug, Default)]
pub struct KnownHostsParse {
    pub entries: Vec<KnownEntry>,
    pub hashed: usize,
    pub invalid: usize,
}

fn host_port(h: &str) -> String {
    if let Some(rest) = h.strip_prefix('[')
        && let Some((host, port)) = rest.split_once("]:")
    {
        return format!("{}:{port}", host.to_lowercase());
    }
    format!("{}:22", h.to_lowercase())
}

pub fn parse(text: &str) -> KnownHostsParse {
    let mut out = KnownHostsParse::default();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let mut parts = line.split_whitespace();
        let mut first = parts.next().unwrap_or_default();
        if first.starts_with('@') {
            // @cert-authority / @revoked markers are not supported.
            out.invalid += 1;
            continue;
        }
        if first.starts_with("|1|") {
            out.hashed += 1;
            continue;
        }
        let (Some(kt), Some(b64)) = (parts.next(), parts.next()) else {
            out.invalid += 1;
            continue;
        };
        let Ok(info) = kiitos_ssh::keys::parse_public(&format!("{kt} {b64}")) else {
            out.invalid += 1;
            continue;
        };
        if first.is_empty() {
            first = "";
        }
        for h in first
            .split(',')
            .filter(|h| !h.is_empty() && !h.contains(['*', '?', '!']))
        {
            out.entries.push((
                host_port(h),
                info.algorithm.clone(),
                info.fingerprint_sha256.clone(),
                info.public_key.clone(),
            ));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_plain_hashed_and_ports() {
        let k = kiitos_ssh::keys::generate(kiitos_ssh::keys::KeyAlgorithm::Ed25519, "").unwrap();
        let pk = k
            .info
            .public_key
            .split_whitespace()
            .take(2)
            .collect::<Vec<_>>()
            .join(" ");
        let text =
            format!("web-01,10.0.1.10 {pk}\n[db]:2222 {pk}\n|1|abc=|def= {pk}\n#c\nbroken\n");
        let r = parse(&text);
        assert_eq!(r.entries.len(), 3);
        assert_eq!(r.entries[0].0, "web-01:22");
        assert_eq!(r.entries[2].0, "db:2222");
        assert_eq!(r.hashed, 1);
        assert_eq!(r.invalid, 1);
    }
}
