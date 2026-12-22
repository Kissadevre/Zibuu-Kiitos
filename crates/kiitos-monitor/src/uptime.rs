//! Uptime over observed time only (docs/adr/0002-sin-daemon.md).

use serde::Serialize;
use ts_rs::TS;

/// A result as stored: timestamp (ms) and whether it counted as available.
#[derive(Debug, Clone, Copy)]
pub struct Sample {
    pub ts_ms: i64,
    pub up: bool,
}

/// Interval in which the app was running (ms).
#[derive(Debug, Clone, Copy)]
pub struct Observed {
    pub start: i64,
    pub end: i64,
}

#[derive(Debug, Clone, Copy, Default, Serialize, TS)]
#[ts(export)]
pub struct UptimeStats {
    /// Percentage of observed time available (None without data).
    pub uptime: Option<f64>,
    /// Percentage of the period that was observed.
    pub coverage: f64,
}

/// Each sample covers time until the next sample, capped by `interval_ms * 2`
/// and by the end of the observed interval it belongs to.
pub fn compute(
    samples: &[Sample],
    observed: &[Observed],
    from: i64,
    to: i64,
    interval_ms: i64,
) -> UptimeStats {
    let period = (to - from).max(1);
    let mut covered = 0i64;
    for o in observed {
        let s = o.start.max(from);
        let e = o.end.min(to);
        if e > s {
            covered += e - s;
        }
    }
    let mut up_ms = 0i64;
    let mut total_ms = 0i64;
    let cap = interval_ms.max(1000) * 2;
    for (i, s) in samples.iter().enumerate() {
        if s.ts_ms < from || s.ts_ms >= to {
            continue;
        }
        let next = samples.get(i + 1).map_or(to, |n| n.ts_ms.min(to));
        let session_end = observed
            .iter()
            .find(|o| o.start <= s.ts_ms && s.ts_ms <= o.end)
            .map_or(s.ts_ms + cap, |o| o.end);
        let span = (next.min(session_end).min(s.ts_ms + cap) - s.ts_ms).max(0);
        total_ms += span;
        if s.up {
            up_ms += span;
        }
    }
    #[allow(clippy::cast_precision_loss)]
    UptimeStats {
        uptime: (total_ms > 0).then(|| up_ms as f64 * 100.0 / total_ms as f64),
        coverage: (covered as f64 * 100.0 / period as f64).min(100.0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gaps_are_not_downtime() {
        // App open 0..100s and 200..300s; checks every 10s; one failure at 50s.
        let mut samples = Vec::new();
        for t in (0..100).step_by(10).chain((200..300).step_by(10)) {
            samples.push(Sample {
                ts_ms: t * 1000,
                up: t != 50,
            });
        }
        let observed = [
            Observed {
                start: 0,
                end: 100_000,
            },
            Observed {
                start: 200_000,
                end: 300_000,
            },
        ];
        let s = compute(&samples, &observed, 0, 300_000, 10_000);
        assert!((s.coverage - 66.666).abs() < 0.1, "{s:?}");
        assert!((s.uptime.unwrap() - 95.0).abs() < 0.01, "{s:?}");
    }

    #[test]
    fn no_data() {
        let s = compute(&[], &[], 0, 1000, 10_000);
        assert!(s.uptime.is_none());
        assert_eq!(s.coverage, 0.0);
    }
}
