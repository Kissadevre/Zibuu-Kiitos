//! Application settings (stored as one JSON value).

use serde::{Deserialize, Serialize};
use ts_rs::TS;

pub const KEY: &str = "app";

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
    pub language: String,
    pub agent_path: Option<String>,
    /// `stable` or `beta`.
    pub update_channel: String,
    pub check_updates: bool,
    pub crash_reports: bool,
    pub sftp_concurrency: u32,
    pub sftp_show_hidden: bool,
    pub monitor_concurrency: u32,
    pub check_retention_days: u32,
    pub rollup_retention_days: u32,
    pub terminal: TerminalSettings,
    pub onboarding_done: bool,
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
            language: "es".into(),
            agent_path: None,
            update_channel: "stable".into(),
            check_updates: true,
            crash_reports: false,
            sftp_concurrency: 3,
            sftp_show_hidden: false,
            monitor_concurrency: 16,
            check_retention_days: 30,
            rollup_retention_days: 365,
            terminal: TerminalSettings::default(),
            onboarding_done: false,
        }
    }
}
