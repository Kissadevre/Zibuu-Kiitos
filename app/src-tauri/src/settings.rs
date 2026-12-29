//! Application settings (stored as one JSON value).

use serde::{Deserialize, Serialize};
use ts_rs::TS;

pub const KEY: &str = "app";

/// Modules the user can turn off. Hosts, settings and the access screens
/// (tunnels, identities, known hosts, import and export) are always on.
pub const OPTIONAL_MODULES: [&str; 9] = [
    "keys",
    "sftp",
    "docker",
    "system",
    "minecraft",
    "desktops",
    MONITORING,
    ZABBIX,
    AUTOMATIONS,
];
// Modules with background work.
pub const MONITORING: &str = "monitoring";
pub const ZABBIX: &str = "zabbix";
pub const AUTOMATIONS: &str = "automations";

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(default)]
#[ts(export)]
pub struct TerminalSettings {
    pub font_family: String,
    pub font_size: u32,
    pub theme: String,
    pub cursor_style: String,
    pub cursor_blink: bool,
    pub scrollback: u32,
    pub copy_on_select: bool,
    pub confirm_multiline_paste: bool,
    pub auto_reconnect: bool,
    pub local_shell: Option<String>,
}

impl Default for TerminalSettings {
    fn default() -> Self {
        Self {
            font_family: "JetBrains Mono".into(),
            font_size: 14,
            theme: "zibuu-night".into(),
            cursor_style: "block".into(),
            cursor_blink: true,
            scrollback: 10_000,
            copy_on_select: false,
            confirm_multiline_paste: true,
            auto_reconnect: false,
            local_shell: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(default)]
#[ts(export)]
pub struct AppSettings {
    /// Minutes of inactivity before locking; 0 disables auto-lock.
    pub autolock_minutes: u32,
    pub lock_on_suspend: bool,
    pub remember_on_device: bool,
    pub close_to_tray: bool,
    pub start_with_system: bool,
    /// `system`, `light` or `dark`.
    pub theme: String,
    /// `compact` or `comfortable`.
    pub density: String,
    /// `system` or the code of a folder in `app/src/locales`.
    pub language: String,
    pub agent_path: Option<String>,
    /// `stable` or `beta`.
    pub update_channel: String,
    pub check_updates: bool,
    pub crash_reports: bool,
    /// Detailed log, to find out why something fails.
    pub debug_logging: bool,
    pub sftp_concurrency: u32,
    pub sftp_show_hidden: bool,
    pub monitor_concurrency: u32,
    /// Seconds between readings of the server overview (2–60).
    pub stats_interval_secs: u32,
    pub check_retention_days: u32,
    pub rollup_retention_days: u32,
    pub terminal: TerminalSettings,
    pub onboarding_done: bool,
    /// Modules turned off by the user; their data is kept. Stored as the
    /// disabled ones so that a new module starts enabled.
    pub disabled_modules: Vec<String>,
}

impl AppSettings {
    pub fn module_enabled(&self, module: &str) -> bool {
        !self.disabled_modules.iter().any(|m| m == module)
    }

    /// Drops unknown, mandatory and repeated names, in a stable order.
    pub fn normalize_modules(&mut self) {
        let off = std::mem::take(&mut self.disabled_modules);
        self.disabled_modules = OPTIONAL_MODULES
            .iter()
            .filter(|m| off.iter().any(|o| o == *m))
            .map(ToString::to_string)
            .collect();
    }
}

/// Locale of the system, such as `es-MX`.
pub fn system_locale() -> Option<String> {
    sys_locale::get_locale()
}

/// Language of the texts written by Rust.
pub fn apply_language(setting: &str) {
    kiitos_i18n::set_language(setting, system_locale().as_deref());
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            autolock_minutes: 15,
            lock_on_suspend: false,
            remember_on_device: false,
            close_to_tray: true,
            start_with_system: false,
            theme: "system".into(),
            density: "compact".into(),
            language: "system".into(),
            agent_path: None,
            update_channel: "stable".into(),
            check_updates: true,
            crash_reports: false,
            debug_logging: false,
            sftp_concurrency: 3,
            sftp_show_hidden: false,
            monitor_concurrency: 16,
            stats_interval_secs: 5,
            check_retention_days: 30,
            rollup_retention_days: 365,
            terminal: TerminalSettings::default(),
            onboarding_done: false,
            disabled_modules: Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_saved_before_modules_keep_everything_on() {
        let s: AppSettings = serde_json::from_str(r#"{"autolock_minutes":5}"#).unwrap();
        assert!(OPTIONAL_MODULES.iter().all(|m| s.module_enabled(m)));
    }

    #[test]
    fn normalizes_disabled_modules() {
        let mut s = AppSettings {
            disabled_modules: ["zabbix", "hosts", "settings", "docker", "zabbix", "nope"]
                .map(String::from)
                .to_vec(),
            ..Default::default()
        };
        s.normalize_modules();
        assert_eq!(s.disabled_modules, ["docker", "zabbix"]);
        assert!(!s.module_enabled(ZABBIX) && s.module_enabled(MONITORING));
        assert!(s.module_enabled("hosts"));
    }
}
