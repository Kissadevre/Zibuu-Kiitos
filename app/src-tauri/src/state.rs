//! Global application state.

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicI64, Ordering};
use std::time::Duration;

use kiitos_core::{Db, now_ms};
use kiitos_ssh::SshConnection;
use kiitos_ssh::forward::RunningForward;
use kiitos_term_local::LocalTerminal;
use kiitos_vault::UnlockedVault;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter};
use tokio::sync::{Mutex, RwLock, mpsc, oneshot};
use ts_rs::TS;

use crate::error::{AppError, AppResult};
use crate::settings::{self, AppSettings};

pub const KEYRING_SERVICE: &str = "net.zibuu.kiitos";
/// Keyring account for a vault, derived from its salt so that two databases
/// never share a remembered key.
pub fn keyring_user(meta: &kiitos_vault::VaultMeta) -> String {
    let id: String = meta
        .salt
        .iter()
        .take(8)
        .map(|b| format!("{b:02x}"))
        .collect();
    format!("vault-dek-{id}")
}

/// A terminal tab backend.
pub enum TermSession {
    Ssh {
        host_id: String,
        input: mpsc::UnboundedSender<kiitos_ssh::shell::ShellInput>,
    },
    Local {
        term: LocalTerminal,
    },
}

/// Answer to an interactive prompt raised by the backend.
#[derive(Debug, Clone, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[ts(export)]
pub enum PromptAnswer {
    /// Host key: reject, accept once, or trust permanently.
    HostKey { decision: HostKeyDecision },
    /// Password or passphrase typed by the user; `None` cancels.
    Secret {
        value: Option<String>,
        remember: bool,
    },
    /// SFTP conflict decision.
    Conflict {
        decision: kiitos_sftp::queue::ConflictDecision,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum HostKeyDecision {
    Reject,
    Once,
    Always,
}

/// Vault status for the interface.
#[derive(Debug, Clone, Serialize, TS)]
#[ts(export)]
pub struct VaultStatus {
    pub exists: bool,
    pub unlocked: bool,
    pub keyring_available: bool,
    pub remember_on_device: bool,
}

/// A pooled SSH connection and the settings it was opened with.
pub type PooledConnection = (Arc<SshConnection>, Vec<kiitos_core::hosts::ResolvedHost>);

/// An SFTP session bound to the SSH connection it was opened on.
pub type PooledSftp = (Arc<SshConnection>, Arc<russh_sftp::client::SftpSession>);

pub struct ActiveForward {
    pub forward_id: String,
    pub host_id: String,
    pub running: RunningForward,
    pub started_at: i64,
}

pub struct AppState {
    pub app: AppHandle,
    pub db: Db,
    vault: RwLock<Option<Arc<UnlockedVault>>>,
    last_activity: AtomicI64,
    pub sessions: Mutex<HashMap<String, TermSession>>,
    pub connections: Mutex<HashMap<String, PooledConnection>>,
    pub connect_locks: Mutex<HashMap<String, Arc<Mutex<()>>>>,
    pub forwards: Mutex<HashMap<String, ActiveForward>>,
    pub prompts: Mutex<HashMap<String, oneshot::Sender<PromptAnswer>>>,
    pub settings: RwLock<AppSettings>,
    pub app_version: String,
    pub sftp_sessions: Mutex<HashMap<String, PooledSftp>>,
    pub transfer_queue: Mutex<Option<Arc<kiitos_sftp::TransferQueue>>>,
    pub engine: crate::monitoring::Engine,
    pub monitor_sem: Mutex<Option<(u32, Arc<tokio::sync::Semaphore>)>>,
    pub zabbix: crate::commands::zabbix::ZabbixState,
    pub runs: crate::commands::automations::Runs,
    pub pending_update: Mutex<Option<tauri_plugin_updater::Update>>,
    /// Key files picked for import, kept out of the WebView.
    pub picked_keys: Mutex<HashMap<String, zeroize::Zeroizing<String>>>,
    /// Backup file chosen for restore, before its password is given.
    pub backup_file: Mutex<Option<std::path::PathBuf>>,
    /// Decrypted backup waiting for the user's restore choice.
    pub pending_restore: Mutex<Option<crate::commands::backup::PendingRestore>>,
    /// sudo passwords given in this run (cleared on lock), with the
    /// destination (`user@address:port`) they were given for.
    pub sudo_passwords: Mutex<HashMap<String, (String, zeroize::Zeroizing<String>)>>,
    /// Whether sudo needs a password, per host.
    pub sudo_modes: Mutex<HashMap<String, crate::remote::SudoMode>>,
    /// Last reading of each host, to compare with the next one.
    pub stats_samples: Mutex<HashMap<String, crate::commands::system::StatsSample>>,
    /// The interface holds unsaved editor text: quitting asks first.
    pub unsaved: std::sync::atomic::AtomicBool,
    /// Running log streams (abort handles).
    pub log_streams: Mutex<HashMap<String, crate::commands::server::RunningStream>>,
    /// Open VNC sessions.
    pub vnc_sessions: Mutex<HashMap<String, crate::commands::vnc::VncSession>>,
}

impl AppState {
    pub async fn new(app: AppHandle, db: Db, app_version: String) -> Self {
        let s: AppSettings = db
            .setting(settings::KEY)
            .await
            .ok()
            .flatten()
            .unwrap_or_default();
        Self {
            app,
            db,
            vault: RwLock::new(None),
            last_activity: AtomicI64::new(now_ms()),
            sessions: Mutex::default(),
            connections: Mutex::default(),
            connect_locks: Mutex::default(),
            forwards: Mutex::default(),
            prompts: Mutex::default(),
            settings: RwLock::new(s),
            app_version,
            sftp_sessions: Mutex::default(),
            transfer_queue: Mutex::default(),
            engine: crate::monitoring::Engine::default(),
            monitor_sem: Mutex::default(),
            zabbix: crate::commands::zabbix::ZabbixState::default(),
            runs: crate::commands::automations::Runs::default(),
            pending_update: Mutex::default(),
            picked_keys: Mutex::default(),
            backup_file: Mutex::default(),
            pending_restore: Mutex::default(),
            sudo_passwords: Mutex::default(),
            sudo_modes: Mutex::default(),
            stats_samples: Mutex::default(),
            log_streams: Mutex::default(),
            vnc_sessions: Mutex::default(),
            unsaved: std::sync::atomic::AtomicBool::new(false),
        }
    }

    pub fn touch(&self) {
        self.last_activity.store(now_ms(), Ordering::Relaxed);
    }

    pub async fn settings(&self) -> AppSettings {
        self.settings.read().await.clone()
    }

    pub async fn module_enabled(&self, module: &str) -> bool {
        self.settings.read().await.module_enabled(module)
    }

    /// The unlocked vault or `locked`.
    /// Does not count as user activity: polling must not defer auto-lock.
    pub async fn vault(&self) -> AppResult<Arc<UnlockedVault>> {
        self.vault
            .read()
            .await
            .clone()
            .ok_or(AppError::Core(kiitos_core::CoreError::Locked))
    }

    /// The vault if unlocked, without counting as user activity.
    pub async fn vault_if_unlocked(&self) -> Option<Arc<UnlockedVault>> {
        self.vault.read().await.clone()
    }

    /// Semaphore for concurrent checks, rebuilt when the setting changes.
    pub async fn monitor_semaphore(&self, n: u32) -> Arc<tokio::sync::Semaphore> {
        let mut g = self.monitor_sem.lock().await;
        match g.as_ref() {
            Some((size, sem)) if *size == n => sem.clone(),
            _ => {
                let sem = crate::monitoring::semaphore(n);
                *g = Some((n, sem.clone()));
                sem
            }
        }
    }

    pub async fn is_unlocked(&self) -> bool {
        self.vault.read().await.is_some()
    }

    pub async fn set_vault(&self, v: UnlockedVault) {
        *self.vault.write().await = Some(Arc::new(v));
        self.touch();
        let _ = self.app.emit("vault://unlocked", ());
    }

    pub async fn lock(&self) {
        // The key goes first: whatever checks "still unlocked?" before
        // keeping a secret (sudo passwords) then sees it locked.
        let was = self.vault.write().await.take().is_some();
        self.picked_keys.lock().await.clear();
        self.sudo_passwords.lock().await.clear();
        crate::commands::server::stop_all_streams(self).await;
        crate::commands::vnc::close_all(self).await;
        // A decrypted backup holds its data key: drop it with the vault.
        // Same order as `backup_unlock`: file first, then the decrypted copy.
        let mut file = self.backup_file.lock().await;
        *self.pending_restore.lock().await = None;
        *file = None;
        drop(file);
        if was {
            let _ = self.app.emit("vault://locked", ());
        }
    }

    /// Whether an OS keyring answers (checked once per run).
    pub async fn keyring_available() -> bool {
        static AVAILABLE: tokio::sync::OnceCell<bool> = tokio::sync::OnceCell::const_new();
        *AVAILABLE
            .get_or_init(|| async {
                keyring_blocking(|| keyring::Entry::new(KEYRING_SERVICE, "probe").is_ok())
                    .await
                    .unwrap_or(false)
            })
            .await
    }

    pub async fn status(&self) -> AppResult<VaultStatus> {
        Ok(VaultStatus {
            exists: self.db.vault_meta().await?.is_some(),
            unlocked: self.is_unlocked().await,
            keyring_available: Self::keyring_available().await,
            remember_on_device: self.settings.read().await.remember_on_device,
        })
    }

    async fn keyring_account(&self) -> Option<String> {
        self.db
            .vault_meta()
            .await
            .ok()
            .flatten()
            .map(|m| keyring_user(&m))
    }

    pub async fn remember_dek(&self, v: &UnlockedVault) -> AppResult<()> {
        use base64::Engine;
        use kiitos_vault::secrecy::ExposeSecret;
        let account = self
            .keyring_account()
            .await
            .ok_or(AppError::Core(kiitos_core::CoreError::VaultMissing))?;
        let dek = v.export_dek();
        let encoded = zeroize::Zeroizing::new(
            base64::engine::general_purpose::STANDARD.encode(dek.expose_secret()),
        );
        keyring_blocking(move || {
            keyring::Entry::new(KEYRING_SERVICE, &account)
                .and_then(|entry| entry.set_password(&encoded))
                .map_err(|e| AppError::coded("keyring", e.to_string()))
        })
        .await
        .unwrap_or_else(|| Err(AppError::coded("keyring", "the keyring did not answer")))
    }

    pub async fn forget_dek(&self) {
        if let Some(account) = self.keyring_account().await {
            keyring_blocking(move || {
                if let Ok(e) = keyring::Entry::new(KEYRING_SERVICE, &account) {
                    let _ = e.delete_credential();
                }
            })
            .await;
        }
    }

    /// Tries to unlock with a DEK remembered in the OS keyring for this vault.
    /// The key is checked against an existing secret before it is accepted.
    pub async fn try_unlock_from_keyring(&self) -> bool {
        use base64::Engine;
        if !self.settings.read().await.remember_on_device {
            return false;
        }
        let Some(account) = self.keyring_account().await else {
            return false;
        };
        let read = keyring_blocking(move || {
            keyring::Entry::new(KEYRING_SERVICE, &account)
                .and_then(|entry| entry.get_password())
                .ok()
                .map(zeroize::Zeroizing::new)
        })
        .await
        .flatten();
        let Some(text) = read else {
            return false;
        };
        let Ok(bytes) = base64::engine::general_purpose::STANDARD.decode(text.as_bytes()) else {
            return false;
        };
        let bytes = zeroize::Zeroizing::new(bytes);
        let Some(v) = UnlockedVault::from_dek_bytes(&bytes) else {
            return false;
        };
        if let Ok(Some(sid)) = self.db.any_secret_id().await
            && self.db.get_secret(&v, &sid).await.is_err()
        {
            tracing::warn!("remembered key does not match this vault; ignoring it");
            return false;
        }
        self.set_vault(v).await;
        true
    }

    /// Registers a prompt and waits for the interface's answer.
    pub async fn ask(
        &self,
        event: &str,
        payload: serde_json::Value,
        timeout: Duration,
    ) -> Option<PromptAnswer> {
        let id = kiitos_core::new_id();
        let (tx, rx) = oneshot::channel();
        self.prompts.lock().await.insert(id.clone(), tx);
        let mut body = payload;
        if let Some(obj) = body.as_object_mut() {
            obj.insert("request_id".into(), serde_json::Value::String(id.clone()));
        }
        let _ = self.app.emit(event, body);
        let res = tokio::time::timeout(timeout, rx)
            .await
            .ok()
            .and_then(Result::ok);
        self.prompts.lock().await.remove(&id);
        res
    }

    /// Background task: auto-lock after inactivity.
    pub fn spawn_autolock(state: Arc<AppState>) {
        tauri::async_runtime::spawn(async move {
            let mut last_tick = now_ms();
            loop {
                tokio::time::sleep(Duration::from_secs(15)).await;
                let now = now_ms();
                let s = state.settings().await;
                // A large gap between ticks means the computer was suspended.
                let suspended = now - last_tick > 120_000;
                last_tick = now;
                if suspended && s.lock_on_suspend {
                    state.lock().await;
                    continue;
                }
                if s.autolock_minutes == 0 || !state.is_unlocked().await {
                    continue;
                }
                let idle = now - state.last_activity.load(Ordering::Relaxed);
                if idle > i64::from(s.autolock_minutes) * 60_000 {
                    state.lock().await;
                }
            }
        });
    }
}

/// Runs a keyring call off the async workers with a time limit: a secret
/// service that never answers (no keyring daemon, a locked session) must not
/// freeze the app. `None` when it did not answer in time.
async fn keyring_blocking<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> Option<T> {
    // Keyring operations run one after another, even past the time limit: a
    // late write cannot land after a later delete.
    static ORDER: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let task = tokio::task::spawn_blocking(move || {
        let _turn = ORDER
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        f()
    });
    match tokio::time::timeout(std::time::Duration::from_secs(5), task).await {
        Ok(Ok(v)) => Some(v),
        _ => {
            tracing::warn!("the OS keyring did not answer in time");
            None
        }
    }
}
