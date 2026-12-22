//! ICMP echo without administrator rights.
//!
//! Linux/macOS: unprivileged ICMP sockets (`surge-ping`), falling back to the
//! system `ping`. Windows: the system `ping` (its API needs no admin rights,
//! and raw sockets would). See docs/MULTIPLATAFORMA.md.

use std::net::IpAddr;
use std::time::Duration;

pub struct PingResult {
    pub sent: u32,
    pub received: u32,
    pub avg: Duration,
}

pub async fn ping(ip: IpAddr, count: u32, timeout: Duration) -> Result<PingResult, String> {
    #[cfg(unix)]
    {
        match socket_ping(ip, count, timeout).await {
            Ok(r) => return Ok(r),
            Err(e) => tracing::debug!("ICMP socket unavailable ({e}), using system ping"),
        }
    }
    system_ping(ip, count, timeout).await
}

#[cfg(unix)]
async fn socket_ping(ip: IpAddr, count: u32, timeout: Duration) -> Result<PingResult, String> {
    use surge_ping::{Client, Config, ICMP, PingIdentifier, PingSequence};
    let config = match ip {
        IpAddr::V4(_) => Config::default(),
        IpAddr::V6(_) => Config::builder().kind(ICMP::V6).build(),
    };
    let client = Client::new(&config).map_err(|e| e.to_string())?;
    let ident = PingIdentifier(u16::try_from(std::process::id() & 0xffff).unwrap_or(1));
    let mut pinger = client.pinger(ip, ident).await;
    let per = timeout / (count + 1).max(2);
    pinger.timeout(per);
    let mut received = 0;
    let mut total = Duration::ZERO;
    for seq in 0..count {
        if let Ok((_, rtt)) = pinger
            .ping(PingSequence(u16::try_from(seq).unwrap_or(0)), &[0; 32])
            .await
        {
            received += 1;
            total += rtt;
        }
    }
    Ok(PingResult {
        sent: count,
        received,
        avg: if received > 0 {
            total / received
        } else {
            Duration::ZERO
        },
    })
}

/// Parses `time=12.3 ms` / `tiempo=12ms` / `time<1ms` from any locale.
pub(crate) fn parse_times(output: &str) -> Vec<f64> {
    // Only per-reply "time=…" fields; Windows summaries ("Minimum = 12ms")
    // must not count as replies.
    let re = regex::Regex::new(
        r"(?i)\b(?:time|tiempo|zeit|temps|tempo|czas|tid)\s*[=<]\s*(\d+(?:[.,]\d+)?)\s*ms",
    )
    .expect("valid regex");
    re.captures_iter(output)
        .filter_map(|c| c[1].replace(',', ".").parse().ok())
        .collect()
}

async fn system_ping(ip: IpAddr, count: u32, timeout: Duration) -> Result<PingResult, String> {
    let wait_ms = (timeout.as_millis() / u128::from(count.max(1))).clamp(500, 10_000);
    let mut cmd = tokio::process::Command::new("ping");
    // A timed-out check must not leave `ping` running.
    cmd.kill_on_drop(true);
    #[cfg(windows)]
    {
        cmd.args([
            "-n",
            &count.to_string(),
            "-w",
            &wait_ms.to_string(),
            &ip.to_string(),
        ]);
        // CREATE_NO_WINDOW: no console flashes.
        cmd.creation_flags(0x0800_0000);
    }
    #[cfg(target_os = "macos")]
    {
        let _ = wait_ms;
        cmd.args([
            "-c",
            &count.to_string(),
            "-W",
            &wait_ms.to_string(),
            &ip.to_string(),
        ]);
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let secs = (wait_ms / 1000).max(1);
        if ip.is_ipv6() {
            cmd.arg("-6");
        }
        cmd.args([
            "-c",
            &count.to_string(),
            "-W",
            &secs.to_string(),
            &ip.to_string(),
        ]);
    }
    let out = cmd
        .output()
        .await
        .map_err(|e| format!("ping no disponible: {e}"))?;
    let text = String::from_utf8_lossy(&out.stdout);
    let times = parse_times(&text);
    let received = u32::try_from(times.len()).unwrap_or(0);
    let avg = if times.is_empty() {
        Duration::ZERO
    } else {
        #[allow(clippy::cast_precision_loss)]
        Duration::from_secs_f64(times.iter().sum::<f64>() / times.len() as f64 / 1000.0)
    };
    Ok(PingResult {
        sent: count,
        received: received.min(count),
        avg,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_localized_outputs() {
        let linux =
            "64 bytes from 10.0.0.1: icmp_seq=1 ttl=64 time=0.045 ms\n64 bytes: time=1.5 ms";
        assert_eq!(parse_times(linux), vec![0.045, 1.5]);
        let win_es = "Respuesta desde 10.0.0.1: bytes=32 tiempo=12ms TTL=64\nRespuesta desde 10.0.0.1: bytes=32 tiempo<1m TTL=64\nbytes=32 tiempo<1ms TTL=64";
        assert_eq!(parse_times(win_es), vec![12.0, 1.0]);
        assert!(parse_times("Request timed out.").is_empty());
        let win_en = "Reply from 10.0.0.1: bytes=32 time=12ms TTL=64\nRequest timed out.\n    Minimum = 12ms, Maximum = 12ms, Average = 12ms";
        assert_eq!(parse_times(win_en), vec![12.0]);
    }

    #[tokio::test]
    async fn pings_localhost() {
        let r = ping("127.0.0.1".parse().unwrap(), 2, Duration::from_secs(4))
            .await
            .unwrap();
        assert_eq!(r.sent, 2);
        assert!(r.received >= 1);
    }
}
