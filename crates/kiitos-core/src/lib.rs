//! Kiitos core: models, persistence (SQLite) and the secret store.
//!
//! Every type exported to the interface derives `ts_rs::TS`; running
//! `cargo test` regenerates `app/src/bindings/`.

pub mod audit;
pub mod automations;
pub mod backup;
pub mod db;
pub mod error;
pub mod hosts;
pub mod keys;
pub mod known_hosts;
pub mod log_favorites;
pub mod minecraft;
pub mod monitors;
pub mod secrets;
pub mod settings;
pub mod sftp;
pub mod vnc;
pub mod workspaces;
pub mod zabbix;

pub use db::Db;
pub use error::{CoreError, Result};

/// Current time in Unix milliseconds.
pub fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
        .unwrap_or_default()
}

/// Civil date `(year, month, day)` and seconds of day for Unix milliseconds (UTC).
fn civil(ms: i64) -> (i64, i64, i64, i64) {
    let secs = ms.div_euclid(1000);
    let days = secs.div_euclid(86_400);
    let tod = secs.rem_euclid(86_400);
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + i64::from(m <= 2), m, d, tod)
}

/// RFC 3339 timestamp in UTC, e.g. `2026-12-21T10:00:00Z`.
pub fn rfc3339(ms: i64) -> String {
    let (y, m, d, tod) = civil(ms);
    format!(
        "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z",
        tod / 3600,
        tod % 3600 / 60,
        tod % 60
    )
}

/// `YYYY-MM-DD` in UTC.
pub fn date_ymd(ms: i64) -> String {
    let (y, m, d, _) = civil(ms);
    format!("{y:04}-{m:02}-{d:02}")
}

/// New sortable id (UUID v7).
pub fn new_id() -> String {
    uuid::Uuid::now_v7().to_string()
}

#[cfg(test)]
mod time_tests {
    #[test]
    fn civil_dates() {
        assert_eq!(super::rfc3339(0), "1970-01-01T00:00:00Z");
        assert_eq!(super::rfc3339(951_782_400_000), "2000-02-29T00:00:00Z");
        assert_eq!(super::rfc3339(1_798_761_599_000), "2026-12-31T23:59:59Z");
        assert_eq!(super::date_ymd(1_798_761_600_000), "2027-01-01");
    }
}
