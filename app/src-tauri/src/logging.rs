//! Application log: daily files, 14 days kept (docs/SEGURIDAD.md).

use std::path::Path;
use std::sync::OnceLock;

use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::util::SubscriberInitExt;
use tracing_subscriber::{EnvFilter, Registry, reload};

const NORMAL: &str = "info,russh=warn,sqlx=warn";
/// `kiitos` covers every crate of the workspace. Of russh, only the modules
/// checked to log negotiation and authentication steps without credentials or
/// traffic. sqlx stays quiet: its statements add nothing for support.
const DEBUG: &str = "info,kiitos=debug,russh=warn,russh::client::kex=debug,russh::client::encrypted=debug,sqlx=warn";

/// Lines of the current log in "Copiar diagnóstico".
const LINES: usize = 200;
const LINES_DEBUG: usize = 2000;
/// Limit of the log in a saved diagnostic.
const MAX_SAVED_BYTES: u64 = 10 * 1024 * 1024;
/// The same for a copied one, enough for all its lines.
const MAX_COPIED_BYTES: u64 = 1024 * 1024;
const SAVED_DAYS: usize = 3;
const MAX_INTERFACE_MESSAGE: usize = 2000;

static FILTER: OnceLock<reload::Handle<EnvFilter, Registry>> = OnceLock::new();

pub fn init(dir: &Path) -> Option<tracing_appender::non_blocking::WorkerGuard> {
    std::fs::create_dir_all(dir).ok()?;
    let appender = tracing_appender::rolling::Builder::new()
        .rotation(tracing_appender::rolling::Rotation::DAILY)
        .filename_prefix("kiitos")
        .filename_suffix("log")
        .max_log_files(14)
        .build(dir)
        .ok()?;
    let (writer, guard) = tracing_appender::non_blocking(appender);
    let custom = EnvFilter::try_from_env("KIITOS_LOG").ok();
    let fixed = custom.is_some();
    let (filter, handle) = reload::Layer::new(custom.unwrap_or_else(|| EnvFilter::new(NORMAL)));
    let _ = tracing_subscriber::registry()
        .with(filter)
        .with(
            tracing_subscriber::fmt::layer()
                .with_writer(writer)
                .with_ansi(false),
        )
        .try_init();
    // `KIITOS_LOG` wins over the setting.
    if !fixed {
        let _ = FILTER.set(handle);
    }
    Some(guard)
}

/// Applies Settings → General → Debug without restarting.
pub fn set_debug(on: bool) {
    let Some(filter) = FILTER.get() else { return };
    if filter
        .reload(EnvFilter::new(if on { DEBUG } else { NORMAL }))
        .is_err()
    {
        return;
    }
    // russh logs through `log`, whose limit was fixed when the log started.
    log::set_max_level(if on {
        log::LevelFilter::Debug
    } else {
        log::LevelFilter::Info
    });
    tracing::info!("debug log {}", if on { "on" } else { "off" });
}

/// Commands called for every key, frame or poll: they would bury the rest.
pub fn is_frequent(command: &str) -> bool {
    matches!(
        command,
        "app_log"
            | "vault_touch"
            | "terminal_write"
            | "terminal_resize"
            | "vnc_send"
            | "vnc_ack"
            | "session_save"
    ) || command.starts_with("plugin:")
}

/// One line, bounded, for a message that comes from the interface.
pub fn interface_message(text: &str) -> String {
    text.chars()
        .take(MAX_INTERFACE_MESSAGE)
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect()
}

fn files(dir: &Path) -> Vec<std::path::PathBuf> {
    let mut files: Vec<_> = std::fs::read_dir(dir)
        .map(|r| {
            r.filter_map(Result::ok)
                .map(|e| e.path())
                .filter(|p| p.extension().is_some_and(|e| e == "log"))
                .collect()
        })
        .unwrap_or_default();
    files.sort();
    files
}

/// Up to `max` bytes from the end of a file, from the start of a line: a day
/// with the debug log on can be long.
fn tail(path: &Path, max: u64) -> String {
    use std::io::{Read, Seek, SeekFrom};
    let read = || -> std::io::Result<Vec<u8>> {
        let mut file = std::fs::File::open(path)?;
        let skipped = file.metadata()?.len().saturating_sub(max);
        file.seek(SeekFrom::Start(skipped))?;
        let mut bytes = Vec::new();
        file.take(max).read_to_end(&mut bytes)?;
        if skipped > 0 {
            let line = bytes.iter().position(|b| *b == b'\n').map_or(0, |n| n + 1);
            bytes.drain(..line);
        }
        Ok(bytes)
    };
    String::from_utf8_lossy(&read().unwrap_or_default()).into_owned()
}

/// The last lines of the current log.
pub fn recent(dir: &Path, debug: bool) -> String {
    let text = files(dir)
        .last()
        .map(|p| tail(p, MAX_COPIED_BYTES))
        .unwrap_or_default();
    let lines: Vec<&str> = text.lines().collect();
    let count = if debug { LINES_DEBUG } else { LINES };
    lines[lines.len().saturating_sub(count)..].join("\n")
}

/// The end of the logs of the last days.
pub fn last_days(dir: &Path) -> String {
    last_days_within(dir, MAX_SAVED_BYTES)
}

fn last_days_within(dir: &Path, mut left: u64) -> String {
    let mut days = Vec::new();
    for path in files(dir).iter().rev().take(SAVED_DAYS) {
        if left == 0 {
            break;
        }
        let size = std::fs::metadata(path).map_or(0, |m| m.len());
        days.push(tail(path, left));
        left = left.saturating_sub(size);
    }
    days.reverse();
    days.concat()
}

/// The home folder carries the name of the user.
pub fn hide_home(text: &str, home: &str) -> String {
    if home.len() < 2 {
        return text.to_string();
    }
    // Paths printed with `{:?}` have their backslashes doubled.
    text.replace(&home.replace('\\', "\\\\"), "~")
        .replace(home, "~")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filters_are_valid() {
        for f in [NORMAL, DEBUG] {
            assert_eq!(
                EnvFilter::try_new(f)
                    .unwrap()
                    .to_string()
                    .split(',')
                    .count(),
                f.split(',').count()
            );
        }
        // Per-packet and channel logs stay out of the debug mode.
        assert!(!DEBUG.contains("russh=debug") && !DEBUG.contains("trace"));
    }

    #[test]
    fn interface_messages_are_one_bounded_line() {
        assert_eq!(interface_message("a\nb\r\u{1b}[0m"), "a b  [0m");
        assert_eq!(interface_message(&"ñ".repeat(5000)).chars().count(), 2000);
    }

    #[test]
    fn hides_the_home_folder() {
        assert_eq!(hide_home("/home/ana/x", "/home/ana"), "~/x");
        assert_eq!(
            hide_home(r#"C:\Users\ana\x "C:\\Users\\ana\\x""#, r"C:\Users\ana"),
            r#"~\x "~\\x""#
        );
        assert_eq!(hide_home("/a/b", "/"), "/a/b");
    }

    #[test]
    fn reads_the_end_of_the_newest_log() {
        let dir = std::env::temp_dir().join(format!("kiitos-log-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let many: String = (0..2500).map(|n| format!("line {n}\n")).collect();
        std::fs::write(dir.join("kiitos.2026-01-01.log"), "old\n").unwrap();
        std::fs::write(dir.join("kiitos.2026-01-02.log"), many).unwrap();
        assert_eq!(recent(&dir, false).lines().count(), LINES);
        assert_eq!(recent(&dir, true).lines().count(), LINES_DEBUG);
        assert!(recent(&dir, false).ends_with("line 2499"));
        assert!(last_days(&dir).starts_with("old\nline 0\n"));
        // Over the limit: whole lines from the end, and no older day.
        assert_eq!(last_days_within(&dir, 25), "line 2498\nline 2499\n");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
