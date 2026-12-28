//! Minimal SNMP v2c GET client (one OID), enough for availability checks.
//! SNMP v3 is pending (docs/PENDIENTES.md).

use std::time::Duration;

fn encode_len(len: usize, out: &mut Vec<u8>) {
    if len < 0x80 {
        out.push(u8::try_from(len).unwrap_or(0));
    } else {
        let bytes = len.to_be_bytes();
        let first = bytes
            .iter()
            .position(|b| *b != 0)
            .unwrap_or(bytes.len() - 1);
        let n = bytes.len() - first;
        out.push(0x80 | u8::try_from(n).unwrap_or(0));
        out.extend_from_slice(&bytes[first..]);
    }
}

fn tlv(tag: u8, content: &[u8]) -> Vec<u8> {
    let mut out = vec![tag];
    encode_len(content.len(), &mut out);
    out.extend_from_slice(content);
    out
}

fn int(v: i64) -> Vec<u8> {
    let bytes = v.to_be_bytes();
    let mut start = 0;
    while start < 7
        && ((bytes[start] == 0 && bytes[start + 1] & 0x80 == 0)
            || (bytes[start] == 0xff && bytes[start + 1] & 0x80 != 0))
    {
        start += 1;
    }
    tlv(0x02, &bytes[start..])
}

pub(crate) fn encode_oid(oid: &str) -> Result<Vec<u8>, String> {
    let parts: Vec<u64> = oid
        .trim_start_matches('.')
        .split('.')
        .map(|p| {
            p.parse::<u64>()
                .map_err(|_| kiitos_i18n::t!("snmp.oid", oid = oid))
        })
        .collect::<Result<_, _>>()?;
    if parts.len() < 2 {
        return Err(kiitos_i18n::t!("snmp.oid", oid = oid));
    }
    let mut out = vec![
        u8::try_from(parts[0] * 40 + parts[1])
            .map_err(|_| kiitos_i18n::t!("snmp.oid", oid = oid))?,
    ];
    for &p in &parts[2..] {
        let mut stack = vec![u8::try_from(p & 0x7f).unwrap_or(0)];
        let mut v = p >> 7;
        while v > 0 {
            stack.push(0x80 | u8::try_from(v & 0x7f).unwrap_or(0));
            v >>= 7;
        }
        stack.reverse();
        out.extend(stack);
    }
    Ok(tlv(0x06, &out))
}

pub(crate) fn get_request(community: &str, oid: &str, request_id: i64) -> Result<Vec<u8>, String> {
    let varbind = tlv(0x30, &[encode_oid(oid)?, vec![0x05, 0x00]].concat());
    let varbinds = tlv(0x30, &varbind);
    let pdu = tlv(0xa0, &[int(request_id), int(0), int(0), varbinds].concat());
    Ok(tlv(
        0x30,
        &[int(1), tlv(0x04, community.as_bytes()), pdu].concat(),
    ))
}

struct Reader<'a> {
    b: &'a [u8],
    i: usize,
}

impl<'a> Reader<'a> {
    fn read(&mut self) -> Option<(u8, &'a [u8])> {
        let tag = *self.b.get(self.i)?;
        let mut i = self.i + 1;
        let first = *self.b.get(i)?;
        i += 1;
        let len = if first & 0x80 == 0 {
            usize::from(first)
        } else {
            let n = usize::from(first & 0x7f);
            let mut l = 0usize;
            for _ in 0..n {
                l = (l << 8) | usize::from(*self.b.get(i)?);
                i += 1;
            }
            l
        };
        let content = self.b.get(i..i + len)?;
        self.i = i + len;
        Some((tag, content))
    }
}

fn decode_int(c: &[u8]) -> i64 {
    let mut v: i64 = if c.first().is_some_and(|b| b & 0x80 != 0) {
        -1
    } else {
        0
    };
    for b in c {
        v = (v << 8) | i64::from(*b);
    }
    v
}

fn value_to_string(tag: u8, c: &[u8]) -> String {
    match tag {
        0x02 | 0x41 | 0x42 | 0x43 | 0x46 => {
            if tag == 0x02 {
                decode_int(c).to_string()
            } else {
                c.iter()
                    .fold(0u64, |v, b| (v << 8) | u64::from(*b))
                    .to_string()
            }
        }
        0x04 => match std::str::from_utf8(c) {
            Ok(s) if s.chars().all(|ch| !ch.is_control() || ch.is_whitespace()) => s.to_string(),
            _ => c
                .iter()
                .map(|b| format!("{b:02x}"))
                .collect::<Vec<_>>()
                .join(":"),
        },
        0x40 if c.len() == 4 => format!("{}.{}.{}.{}", c[0], c[1], c[2], c[3]),
        0x05 => "null".into(),
        0x80 => "noSuchObject".into(),
        0x81 => "noSuchInstance".into(),
        0x82 => "endOfMibView".into(),
        _ => c.iter().map(|b| format!("{b:02x}")).collect(),
    }
}

pub(crate) fn parse_response(b: &[u8], request_id: i64) -> Result<String, String> {
    let err = || kiitos_i18n::t!("snmp.invalid");
    let mut top = Reader { b, i: 0 };
    let (_, msg) = top.read().ok_or_else(err)?;
    let mut m = Reader { b: msg, i: 0 };
    m.read().ok_or_else(err)?; // version
    m.read().ok_or_else(err)?; // community
    let (tag, pdu) = m.read().ok_or_else(err)?;
    if tag != 0xa2 {
        return Err(err());
    }
    let mut p = Reader { b: pdu, i: 0 };
    let (_, rid) = p.read().ok_or_else(err)?;
    if decode_int(rid) != request_id {
        return Err(kiitos_i18n::t!("snmp.id"));
    }
    let (_, status) = p.read().ok_or_else(err)?;
    let status = decode_int(status);
    p.read().ok_or_else(err)?;
    if status != 0 {
        return Err(format!("error SNMP {status}"));
    }
    let (_, vbs) = p.read().ok_or_else(err)?;
    let (_, vb) = Reader { b: vbs, i: 0 }.read().ok_or_else(err)?;
    let mut v = Reader { b: vb, i: 0 };
    v.read().ok_or_else(err)?;
    let (vt, vc) = v.read().ok_or_else(err)?;
    if matches!(vt, 0x80..=0x82) {
        return Err(value_to_string(vt, vc));
    }
    Ok(value_to_string(vt, vc))
}

pub async fn get_v2c(
    host: &str,
    port: u16,
    community: &str,
    oid: &str,
    timeout: Duration,
) -> Result<String, String> {
    let request_id = i64::from(std::process::id() & 0x7fff) + 1;
    let packet = get_request(
        if community.is_empty() {
            "public"
        } else {
            community
        },
        oid,
        request_id,
    )?;
    let sock = tokio::net::UdpSocket::bind("0.0.0.0:0")
        .await
        .map_err(|e| e.to_string())?;
    sock.connect((host, port))
        .await
        .map_err(|e| format!("SNMP: {e}"))?;
    sock.send(&packet).await.map_err(|e| format!("SNMP: {e}"))?;
    let mut buf = vec![0u8; 65_535];
    let n = tokio::time::timeout(timeout, sock.recv(&mut buf))
        .await
        .map_err(|_| kiitos_i18n::t!("snmp.none"))?
        .map_err(|e| format!("SNMP: {e}"))?;
    parse_response(&buf[..n], request_id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodes_known_request() {
        // sysDescr.0 with community "public", request id 1.
        let p = get_request("public", "1.3.6.1.2.1.1.1.0", 1).unwrap();
        let expected: Vec<u8> = vec![
            0x30, 0x26, 0x02, 0x01, 0x01, 0x04, 0x06, b'p', b'u', b'b', b'l', b'i', b'c', 0xa0,
            0x19, 0x02, 0x01, 0x01, 0x02, 0x01, 0x00, 0x02, 0x01, 0x00, 0x30, 0x0e, 0x30, 0x0c,
            0x06, 0x08, 0x2b, 0x06, 0x01, 0x02, 0x01, 0x01, 0x01, 0x00, 0x05, 0x00,
        ];
        assert_eq!(p, expected);
        assert_eq!(
            encode_oid("1.3.6.1.4.1.2021").unwrap(),
            vec![0x06, 0x07, 0x2b, 6, 1, 4, 1, 0x8f, 0x65]
        );
    }

    #[test]
    fn parses_response() {
        // Build a GetResponse with an OCTET STRING value.
        let value = tlv(0x04, b"Linux web-01");
        let vb = tlv(
            0x30,
            &[encode_oid("1.3.6.1.2.1.1.1.0").unwrap(), value].concat(),
        );
        let pdu = tlv(0xa2, &[int(7), int(0), int(0), tlv(0x30, &vb)].concat());
        let msg = tlv(0x30, &[int(1), tlv(0x04, b"public"), pdu].concat());
        assert_eq!(parse_response(&msg, 7).unwrap(), "Linux web-01");
        assert!(parse_response(&msg, 8).is_err());
        assert_eq!(decode_int(&[0xff]), -1);
        assert_eq!(int(128), vec![0x02, 0x02, 0x00, 0x80]);
    }
}
