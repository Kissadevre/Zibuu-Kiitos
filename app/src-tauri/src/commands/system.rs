//! Sistema module (docs/modulos/sistema.md): server overview, systemd services
//! and saved log files. Live logs use `commands::server` streams.

use std::collections::BTreeMap;
use std::sync::{Arc, Weak};
use std::time::{Duration, Instant};

use kiitos_core::log_favorites::{LogFavorite, LogFavoriteInput};
use kiitos_ssh::SshConnection;
use kiitos_stats::{Sample, ServerStats, StatsError};
use serde::{Deserialize, Serialize};
use tauri::State;
use ts_rs::TS;

use crate::commands::server::{record, safe_unit};
use crate::error::{AppError, AppResult};
use crate::remote::{self, sh_quote};
use crate::state::AppState;

type S<'a> = State<'a, Arc<AppState>>;

/// Units whose stop, restart or disable can cut the way to the server:
/// they need the unit name typed to confirm (ADR 0010).
const CRITICAL: &[&str] = &[
    "ssh",
    "sshd",
    "openvpn",
    "openvpn-server",
    "openvpn-client",
    "wg-quick",
    "networking",
    "NetworkManager",
    "systemd-networkd",
    "systemd-resolved",
    "docker",
    "containerd",
];

#[derive(Debug, Clone, Serialize, TS)]
#[ts(export)]
pub struct SystemUnit {
    /// e.g. `nginx.service`
    pub name: String,
    pub description: String,
    /// `loaded`, `not-found`, `masked`…
    pub load: String,
    /// `active`, `inactive`, `failed`, `activating`…
    pub active: String,
    /// `running`, `exited`, `dead`…
    pub sub: String,
    /// `enabled`, `disabled`, `static`, `masked`… (`""` when unknown)
    pub unit_file_state: String,
    /// Stopping or disabling it may cut access to the server.
    pub critical: bool,
}

#[derive(Debug, Clone, Copy, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum UnitAction {
    Start,
    Stop,
    Restart,
    Reload,
    Enable,
    Disable,
}

impl UnitAction {
    fn verb(self) -> &'static str {
        match self {
            UnitAction::Start => "start",
            UnitAction::Stop => "stop",
            UnitAction::Restart => "restart",
            UnitAction::Reload => "reload",
            UnitAction::Enable => "enable",
            UnitAction::Disable => "disable",
        }
    }

    /// Actions that can take a critical unit away.
    fn risky(self) -> bool {
        matches!(
            self,
            UnitAction::Stop | UnitAction::Restart | UnitAction::Disable
        )
    }
}

/// `nginx.service`, `wg-quick@wg0.service` → `nginx`, `wg-quick`.
fn base_name(unit: &str) -> &str {
    let stem = unit.strip_suffix(".service").unwrap_or(unit);
    stem.split('@').next().unwrap_or(stem)
}

pub fn is_critical(unit: &str) -> bool {
    CRITICAL.contains(&base_name(unit))
}

/// A service unit name (with `.service`), safe for the shell.
fn unit_name(unit: &str) -> AppResult<String> {
    let u = safe_unit(unit)?;
    Ok(if u.ends_with(".service") {
        u.to_string()
    } else {
        format!("{u}.service")
    })
}

/// Parses `systemctl list-units --plain --no-legend` lines.
fn parse_units(out: &str) -> BTreeMap<String, SystemUnit> {
    let mut map = BTreeMap::new();
    for line in out.lines() {
        // A failed unit may start with a "●" marker even with --plain.
        let line = line.trim_start_matches(['●', '*', ' ']);
        let mut parts = line.split_whitespace();
        let (Some(name), Some(load), Some(active), Some(sub)) =
            (parts.next(), parts.next(), parts.next(), parts.next())
        else {
            continue;
        };
        if !name.ends_with(".service") {
            continue;
        }
        let description = parts.collect::<Vec<_>>().join(" ");
        map.insert(
            name.to_string(),
            SystemUnit {
                name: name.to_string(),
                description,
                load: load.to_string(),
                active: active.to_string(),
                sub: sub.to_string(),
                unit_file_state: String::new(),
                critical: is_critical(name),
            },
        );
    }
    map
}

/// Adds `systemctl list-unit-files --plain --no-legend` states; units that
/// are installed but not loaded (disabled) are listed too. An instance not
/// listed by name (`wg-quick@wg0`) takes its template's state.
fn merge_unit_files(map: &mut BTreeMap<String, SystemUnit>, out: &str) {
    let mut templates = BTreeMap::new();
    for line in out.lines() {
        let mut parts = line.split_whitespace();
        let (Some(name), Some(state)) = (parts.next(), parts.next()) else {
            continue;
        };
        // Aliases (`sshd.service` → `ssh.service`) are listed by list-units
        // under their target's name: not separate services.
        if !name.ends_with(".service") || state == "alias" {
            continue;
        }
        // Templates (`foo@.service`) are not units that run by themselves.
        if name.ends_with("@.service") {
            templates.insert(name.to_string(), state.to_string());
            continue;
        }
        map.entry(name.to_string())
            .and_modify(|u| u.unit_file_state = state.to_string())
            .or_insert_with(|| SystemUnit {
                name: name.to_string(),
                description: String::new(),
                load: "not-loaded".into(),
                active: "inactive".into(),
                sub: "dead".into(),
                unit_file_state: state.to_string(),
                critical: is_critical(name),
            });
    }
    // Instances of a known template not listed by name: their own state is
    // asked with `is-enabled` (it is independent of the template's).
    for unit in map.values_mut() {
        if unit.unit_file_state.is_empty()
            && let Some((prefix, _)) = unit.name.split_once('@')
            && templates.contains_key(&format!("{prefix}@.service"))
        {
            unit.unit_file_state = PENDING.to_string();
        }
    }
}

/// Marks instances whose state comes from `systemctl is-enabled`.
const PENDING: &str = "\0pending";

/// Fills the instances marked by [`merge_unit_files`] from one
/// `systemctl is-enabled -- <units…>` answer (one line per unit, in order).
fn apply_is_enabled(map: &mut BTreeMap<String, SystemUnit>, asked: &[String], out: &str) {
    let lines: Vec<&str> = out
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect();
    for (i, name) in asked.iter().enumerate() {
        if let Some(u) = map.get_mut(name) {
            u.unit_file_state = match lines.get(i) {
                Some(state) if asked.len() == lines.len() && !state.contains(' ') => {
                    (*state).to_string()
                }
                _ => String::new(),
            };
        }
    }
}

/// Counters of the last reading and the connection they came from.
pub struct StatsSample {
    connection: Weak<SshConnection>,
    taken: Instant,
    sample: Sample,
}

/// Most output of a reading; a server with thousands of processes fits.
const STATS_OUTPUT: usize = 8 * 1024 * 1024;
/// A reading is compared with the previous one only within these limits:
/// too close gives noise, too far hides what happens now.
const STATS_GAP: std::ops::RangeInclusive<Duration> =
    Duration::from_secs(1)..=Duration::from_secs(90);

/// Overview of the server. With `only_connected`, `None` when there is no
/// open connection to the host: it never starts one.
#[tauri::command]
pub async fn system_stats(
    state: S<'_>,
    host_id: String,
    only_connected: bool,
) -> AppResult<Option<ServerStats>> {
    state.vault().await?;
    let conn = if only_connected {
        match crate::connect::open_connection(&state, &host_id).await? {
            Some(c) => c,
            None => return Ok(None),
        }
    } else {
        crate::connect::connection(&state, &host_id).await?
    };
    let previous = state
        .stats_samples
        .lock()
        .await
        .get(&host_id)
        .filter(|p| {
            STATS_GAP.contains(&p.taken.elapsed())
                && p.connection
                    .upgrade()
                    .is_some_and(|c| Arc::ptr_eq(&c, &conn))
        })
        .map(|p| p.sample.clone());
    // The login shell may not be POSIX: `sh` reads the command.
    let command = format!(
        "sh -c {}",
        sh_quote(&kiitos_stats::command(previous.is_none()))
    );
    let out = tokio::time::timeout(Duration::from_secs(30), conn.exec(&command, STATS_OUTPUT))
        .await
        .map_err(|_| AppError::coded("stats_failed", "timed out"))??;
    let (stats, sample) =
        kiitos_stats::parse(&out.stdout, previous.as_ref()).map_err(|e| match e {
            StatsError::Unsupported(system) => AppError::coded("stats_unsupported", system),
            // Windows has no `sh`; other servers may restrict commands.
            StatsError::Invalid => AppError::coded("stats_failed", out.stderr.trim().to_string()),
        })?;
    state.stats_samples.lock().await.insert(
        host_id,
        StatsSample {
            connection: Arc::downgrade(&conn),
            taken: Instant::now(),
            sample,
        },
    );
    Ok(Some(stats))
}

/// Every service: loaded ones with their state, plus installed ones that
/// are not loaded. Reading needs no sudo.
#[tauri::command]
pub async fn system_units(state: S<'_>, host_id: String) -> AppResult<Vec<SystemUnit>> {
    state.vault().await?;
    let st = state.inner().clone();
    let units = remote::run(
        &st,
        &host_id,
        "LC_ALL=C systemctl list-units --type=service --all --plain --no-legend --no-pager",
        false,
        None,
    )
    .await?;
    if units.exit_code != Some(0) {
        let e = units.stderr.to_lowercase();
        return Err(
            // No systemctl, or systemctl without systemd as init (containers, WSL).
            if e.contains("command not found")
                || e.contains("not found")
                || e.contains("not been booted with systemd")
                || e.contains("failed to connect to bus")
            {
                AppError::coded("systemd_missing", "systemctl is not available")
            } else {
                AppError::coded("system_command", units.stderr.trim().to_string())
            },
        );
    }
    let mut map = parse_units(&units.stdout);
    let files = remote::run(
        &st,
        &host_id,
        "LC_ALL=C systemctl list-unit-files --type=service --plain --no-legend --no-pager",
        false,
        None,
    )
    .await?;
    if files.exit_code != Some(0) {
        return Err(AppError::coded(
            "system_command",
            files.stderr.trim().to_string(),
        ));
    }
    merge_unit_files(&mut map, &files.stdout);
    let asked: Vec<String> = map
        .values()
        .filter(|u| u.unit_file_state == PENDING)
        .map(|u| u.name.clone())
        .collect();
    if !asked.is_empty() {
        let names: String = asked.iter().map(|n| format!(" {}", sh_quote(n))).collect();
        // Non-zero when some are disabled: the lines are what matter.
        let out = remote::run(
            &st,
            &host_id,
            &format!("LC_ALL=C systemctl is-enabled --{names}"),
            false,
            None,
        )
        .await?;
        apply_is_enabled(&mut map, &asked, &out.stdout);
    }
    Ok(map.into_values().collect())
}

/// `systemctl status` of a unit (recent lines included).
#[tauri::command]
pub async fn system_unit_status(state: S<'_>, host_id: String, unit: String) -> AppResult<String> {
    state.vault().await?;
    let st = state.inner().clone();
    let u = unit_name(&unit)?;
    // 0 running, 3 not running: both are a status to show. 4: no such
    // unit; anything else is a failure (bus, permissions…).
    let out = remote::run(
        &st,
        &host_id,
        &format!(
            "LC_ALL=C systemctl status --no-pager -n 30 -- {}",
            sh_quote(&u)
        ),
        false,
        None,
    )
    .await?;
    match out.exit_code {
        Some(0 | 3) => {}
        Some(4) => return Err(AppError::coded("not_found", out.stderr.trim().to_string())),
        _ => {
            return Err(AppError::coded(
                "system_command",
                format!("{}{}", out.stderr, out.stdout).trim().to_string(),
            ));
        }
    }
    Ok(format!("{}{}", out.stdout, out.stderr)
        .trim_end()
        .to_string())
}

/// Runs a unit action through sudo. Stopping, restarting or disabling a
/// critical unit needs `confirm` equal to the unit name.
#[tauri::command]
pub async fn system_unit_action(
    state: S<'_>,
    host_id: String,
    unit: String,
    action: UnitAction,
    confirm: Option<String>,
) -> AppResult<()> {
    state.vault().await?;
    let st = state.inner().clone();
    let u = unit_name(&unit)?;
    if is_critical(&u) && action.risky() {
        let typed = confirm
            .as_deref()
            .map(|c| unit_name(c.trim()).unwrap_or_default());
        if typed.as_deref() != Some(u.as_str()) {
            return Err(AppError::coded(
                "confirm_required",
                "type the unit name to confirm",
            ));
        }
    }
    // A unit enabled only for this boot (`enabled-runtime`) is disabled with
    // `--runtime`; plain `disable` would leave it enabled.
    let mut flags = "";
    if matches!(action, UnitAction::Disable) {
        let now = remote::run(
            &st,
            &host_id,
            &format!("LC_ALL=C systemctl is-enabled -- {}", sh_quote(&u)),
            false,
            None,
        )
        .await?;
        if now.stdout.trim() == "enabled-runtime" {
            flags = " --runtime";
        }
    }
    let cmd = format!("systemctl {}{flags} -- {}", action.verb(), sh_quote(&u));
    let result = match remote::run(&st, &host_id, &cmd, true, None).await {
        Ok(out) if out.exit_code == Some(0) => Ok(()),
        Ok(out) => Err(AppError::coded(
            "system_command",
            format!("{}{}", out.stderr, out.stdout).trim().to_string(),
        )),
        Err(e) => Err(e),
    };
    let outcome = result.as_ref().map(|_| ()).map_err(ToString::to_string);
    record(&st, &host_id, "system", action.verb(), &u, &outcome).await;
    result
}

#[tauri::command]
pub async fn log_favorites(state: S<'_>, host_id: String) -> AppResult<Vec<LogFavorite>> {
    state.vault().await?;
    Ok(state.db.log_favorites(&host_id).await?)
}

#[tauri::command]
pub async fn log_favorite_save(
    state: S<'_>,
    host_id: String,
    input: LogFavoriteInput,
) -> AppResult<LogFavorite> {
    state.vault().await?;
    Ok(state.db.save_log_favorite(&host_id, input).await?)
}

#[tauri::command]
pub async fn log_favorite_delete(state: S<'_>, id: String) -> AppResult<()> {
    state.vault().await?;
    Ok(state.db.delete_log_favorite(&id).await?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_units_and_unit_files() {
        let units = "nginx.service loaded active running A high performance web server\n\
                     ● ssh.service loaded failed failed OpenBSD Secure Shell server\n\
                     wg-quick@wg0.service loaded active exited WireGuard via wg-quick(8) for wg0\n\
                     foo.socket loaded active listening not a service\n";
        let mut map = parse_units(units);
        merge_unit_files(
            &mut map,
            "nginx.service enabled enabled\nssh.service enabled enabled\nsshd.service alias -\nold.service disabled enabled\nalsa-card-wait@.service static -\nwg-quick@.service indirect disabled\n",
        );
        let nginx = &map["nginx.service"];
        assert_eq!(
            (nginx.sub.as_str(), nginx.unit_file_state.as_str()),
            ("running", "enabled")
        );
        assert_eq!(nginx.description, "A high performance web server");
        assert!(map["ssh.service"].critical && map["ssh.service"].active == "failed");
        assert!(map["wg-quick@wg0.service"].critical);
        assert_eq!(map["wg-quick@wg0.service"].unit_file_state, PENDING);
        apply_is_enabled(&mut map, &["wg-quick@wg0.service".to_string()], "enabled\n");
        assert_eq!(map["wg-quick@wg0.service"].unit_file_state, "enabled");
        assert_eq!(map["old.service"].load, "not-loaded");
        assert!(!map.contains_key("alsa-card-wait@.service") && !map.contains_key("foo.socket"));
        assert!(
            !map.contains_key("sshd.service"),
            "aliases are not services"
        );
        assert!(!map["nginx.service"].critical);
    }

    #[test]
    fn unit_names_are_checked() {
        assert_eq!(unit_name("nginx").unwrap(), "nginx.service");
        assert_eq!(
            unit_name("wg-quick@wg0.service").unwrap(),
            "wg-quick@wg0.service"
        );
        assert!(unit_name("nginx; reboot").is_err());
        assert!(unit_name("-H").is_err());
        assert!(unit_name("../etc").is_err());
        assert_eq!(
            unit_name(r"systemd-fsck@dev-disk-by\x2duuid-1234.service").unwrap(),
            r"systemd-fsck@dev-disk-by\x2duuid-1234.service"
        );
        assert!(UnitAction::Disable.risky() && !UnitAction::Start.risky());
    }
}
