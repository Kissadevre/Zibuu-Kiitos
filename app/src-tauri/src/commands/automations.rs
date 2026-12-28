//! Snippets and automations: preview, execution on several hosts with live
//! output, cancellation, history and cron scheduling while the app is open.

use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;
use std::time::Duration;

use kiitos_automation::{HostOps, HostOutcome};
use kiitos_core::automations::{
    Automation, AutomationInput, AutomationRun, RunHost, Snippet, SnippetInput, Step, Targets,
};
use kiitos_core::now_ms;
use serde::Serialize;
use tauri::{Emitter, State};
use tokio::sync::{Mutex, Semaphore, watch};
use ts_rs::TS;

use crate::error::{AppError, AppResult};
use crate::state::AppState;

type S<'a> = State<'a, Arc<AppState>>;

const MAX_OUTPUT: usize = 256 * 1024;

#[derive(Default)]
pub struct Runs {
    pub cancel: Mutex<HashMap<String, watch::Sender<bool>>>,
}

#[derive(Clone, Serialize, TS)]
#[ts(export)]
pub struct RunOutput {
    pub run_id: String,
    pub host_id: String,
    pub chunk: String,
}

#[derive(Clone, Serialize, TS)]
#[ts(export)]
pub struct RunHostStatus {
    pub run_id: String,
    pub host_id: String,
    pub host_name: String,
    /// `running`, `ok`, `failed`, `cancelled`.
    pub status: String,
    pub exit_code: Option<i64>,
}

#[derive(Clone, Serialize, TS)]
#[ts(export)]
pub struct RunFinished {
    pub run_id: String,
    pub automation_id: String,
    pub status: String,
}

#[derive(Serialize, TS)]
#[ts(export)]
pub struct PreviewHost {
    pub host_id: String,
    pub name: String,
    pub address: String,
}

#[derive(Serialize, TS)]
#[ts(export)]
pub struct AutomationPreview {
    pub hosts: Vec<PreviewHost>,
    pub steps: Vec<String>,
    pub variables: BTreeMap<String, String>,
    pub next_run: Option<i64>,
}

// ------------------------------------------------------------------ snippets

#[tauri::command]
pub async fn snippets_list(state: S<'_>) -> AppResult<Vec<Snippet>> {
    state.vault().await?;
    Ok(state.db.list_snippets().await?)
}

#[tauri::command]
pub async fn snippet_save(
    state: S<'_>,
    id: Option<String>,
    input: SnippetInput,
) -> AppResult<Snippet> {
    state.vault().await?;
    Ok(state.db.save_snippet(id.as_deref(), input).await?)
}

#[tauri::command]
pub async fn snippet_delete(state: S<'_>, id: String) -> AppResult<()> {
    state.vault().await?;
    Ok(state.db.delete_snippet(&id).await?)
}

/// Renders a snippet with variables (to paste in a terminal).
#[tauri::command]
pub fn snippet_render(script: String, variables: BTreeMap<String, String>) -> String {
    kiitos_automation::render(&script, &variables)
}

// ------------------------------------------------------------------ automations

#[tauri::command]
pub async fn automations_list(state: S<'_>) -> AppResult<Vec<Automation>> {
    state.vault().await?;
    Ok(state.db.list_automations().await?)
}

#[tauri::command]
pub async fn automation_save(
    state: S<'_>,
    id: Option<String>,
    input: AutomationInput,
) -> AppResult<Automation> {
    state.vault().await?;
    if let Some(expr) = input.schedule.as_deref().filter(|s| !s.trim().is_empty()) {
        kiitos_automation::parse_cron(expr).map_err(|e| AppError::coded("invalid_cron", e))?;
    }
    let a = state.db.save_automation(id.as_deref(), input).await?;
    if a.last_scheduled_at.is_none() {
        state.db.set_last_scheduled(&a.id, now_ms()).await?;
    }
    Ok(state.db.get_automation(&a.id).await?)
}

#[tauri::command]
pub async fn automation_delete(state: S<'_>, id: String) -> AppResult<()> {
    state.vault().await?;
    Ok(state.db.delete_automation(&id).await?)
}

/// Next run times for a cron expression (validation in the form).
#[tauri::command]
pub fn cron_preview(expr: String) -> AppResult<Vec<i64>> {
    let mut out = Vec::new();
    let mut t = now_ms();
    for _ in 0..3 {
        match kiitos_automation::next_run(&expr, t)
            .map_err(|e| AppError::coded("invalid_cron", e))?
        {
            Some(n) => {
                out.push(n);
                t = n;
            }
            None => break,
        }
    }
    Ok(out)
}

/// Dry run: final host list and steps with variables resolved.
#[tauri::command]
pub async fn automation_preview(
    state: S<'_>,
    targets: Targets,
    steps: Vec<Step>,
    variables: BTreeMap<String, String>,
    schedule: Option<String>,
) -> AppResult<AutomationPreview> {
    state.vault().await?;
    let mut hosts = Vec::new();
    for id in state.db.resolve_targets(&targets).await? {
        let h = state.db.get_host(&id).await?;
        hosts.push(PreviewHost {
            host_id: h.id,
            name: h.name,
            address: h.address,
        });
    }
    let steps = steps
        .iter()
        .map(|s| kiitos_automation::describe(s, &variables))
        .collect();
    let next_run = schedule
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .and_then(|s| kiitos_automation::next_run(s, now_ms()).ok().flatten());
    Ok(AutomationPreview {
        hosts,
        steps,
        variables,
        next_run,
    })
}

/// Deletes a temporary transfer file unless disarmed (failure, cancellation).
struct TempGuard(Option<(kiitos_sftp::Endpoint, String)>);

impl TempGuard {
    fn remote(ep: kiitos_sftp::Endpoint, path: String) -> Self {
        Self(Some((ep, path)))
    }

    fn disarm(mut self) {
        self.0 = None;
    }
}

impl Drop for TempGuard {
    fn drop(&mut self) {
        if let Some((ep, path)) = self.0.take() {
            tauri::async_runtime::spawn(async move {
                let _ = ep.remove(&path).await;
            });
        }
    }
}

struct SshOps {
    state: Arc<AppState>,
    host_id: String,
    host_name: String,
}

impl HostOps for SshOps {
    fn exec<'a>(
        &'a self,
        command: &'a str,
        stdin: Option<Vec<u8>>,
        out: &'a (dyn Fn(&str) + Send + Sync),
    ) -> std::pin::Pin<Box<dyn std::future::Future<Output = Result<Option<u32>, String>> + Send + 'a>>
    {
        Box::pin(async move {
            let conn = crate::connect::connection(&self.state, &self.host_id)
                .await
                .map_err(|e| e.to_string())?;
            conn.exec_streaming(command, stdin, |data, _| {
                out(&String::from_utf8_lossy(data))
            })
            .await
            .map_err(|e| e.to_string())
        })
    }

    fn upload<'a>(
        &'a self,
        local: &'a str,
        remote: &'a str,
    ) -> std::pin::Pin<Box<dyn std::future::Future<Output = Result<(), String>> + Send + 'a>> {
        Box::pin(async move {
            let (ep, _) = crate::commands::sftp::endpoint(&self.state, &self.host_id)
                .await
                .map_err(|e| e.to_string())?;
            // Write to a temporary name and replace at the end, so a failed
            // or cancelled upload never destroys the existing file.
            // Unique per transfer, removed if the step fails or is cancelled.
            let temp = format!("{remote}.{}.kiitos-part", kiitos_core::new_id());
            let cleanup = TempGuard::remote(ep.clone(), temp.clone());
            let result = async {
                let mut reader = kiitos_sftp::Endpoint::Local
                    .open_read(local, 0)
                    .await
                    .map_err(|e| e.to_string())?;
                let mut writer = ep
                    .open_write_mode(&temp, 0, Some(0o600))
                    .await
                    .map_err(|e| e.to_string())?;
                tokio::io::copy(&mut reader, &mut writer)
                    .await
                    .map_err(|e| e.to_string())?;
                tokio::io::AsyncWriteExt::shutdown(&mut writer)
                    .await
                    .map_err(|e| e.to_string())?;
                drop(writer);
                if let Some(mode) = ep.stat(remote).await.ok().flatten().and_then(|e| e.mode) {
                    let _ = ep.chmod(&temp, mode).await;
                } else if let Some(mode) = kiitos_sftp::Endpoint::Local
                    .stat(local)
                    .await
                    .ok()
                    .flatten()
                    .and_then(|e| e.mode)
                {
                    let _ = ep.chmod(&temp, mode).await;
                }
                ep.replace(&temp, remote).await.map_err(|e| e.to_string())
            }
            .await;
            if result.is_ok() {
                cleanup.disarm();
            }
            result
        })
    }

    fn download<'a>(
        &'a self,
        remote: &'a str,
        local_dir: &'a str,
    ) -> std::pin::Pin<Box<dyn std::future::Future<Output = Result<String, String>> + Send + 'a>>
    {
        Box::pin(async move {
            let (ep, _) = crate::commands::sftp::endpoint(&self.state, &self.host_id)
                .await
                .map_err(|e| e.to_string())?;
            let mut safe_host: String = self
                .host_name
                .chars()
                .map(|c| {
                    if c.is_alphanumeric() || c == '-' || c == '_' {
                        c
                    } else {
                        '_'
                    }
                })
                .collect();
            if safe_host.trim_matches('_').is_empty() {
                safe_host = "host".into();
            }
            // The id suffix keeps hosts with similar names apart.
            let suffix: String = self
                .host_id
                .chars()
                .rev()
                .take(8)
                .collect::<String>()
                .chars()
                .rev()
                .collect();
            let safe_host = format!("{safe_host}-{suffix}");
            let dir = std::path::Path::new(local_dir).join(safe_host);
            tokio::fs::create_dir_all(&dir)
                .await
                .map_err(|e| e.to_string())?;
            let path = dir.join(kiitos_sftp::endpoint::file_name(remote));
            let temp = dir.join(format!(
                ".{}.{}.kiitos-part",
                kiitos_sftp::endpoint::file_name(remote),
                kiitos_core::new_id()
            ));
            let cleanup =
                TempGuard::remote(kiitos_sftp::Endpoint::Local, temp.display().to_string());
            let result = async {
                let mut reader = ep.open_read(remote, 0).await.map_err(|e| e.to_string())?;
                let mut writer = kiitos_sftp::Endpoint::Local
                    .open_write_mode(&temp.display().to_string(), 0, Some(0o600))
                    .await
                    .map_err(|e| e.to_string())?;
                tokio::io::copy(&mut reader, &mut writer)
                    .await
                    .map_err(|e| e.to_string())?;
                tokio::io::AsyncWriteExt::shutdown(&mut writer)
                    .await
                    .map_err(|e| e.to_string())?;
                drop(writer);
                tokio::fs::rename(&temp, &path)
                    .await
                    .map_err(|e| e.to_string())
            }
            .await;
            result?;
            cleanup.disarm();
            Ok(path.display().to_string())
        })
    }
}

/// Starts a run in the background and returns its id.
pub async fn start_run(
    state: Arc<AppState>,
    a: Automation,
    given: BTreeMap<String, String>,
    trigger: &str,
) -> AppResult<String> {
    let host_ids = state.db.resolve_targets(&a.targets).await?;
    if host_ids.is_empty() {
        return Err(AppError::coded(
            "no_targets",
            "automation has no target hosts",
        ));
    }
    let run_id = state.db.start_run(&a.id, trigger).await?;
    let (cancel_tx, cancel_rx) = watch::channel(false);
    state
        .runs
        .cancel
        .lock()
        .await
        .insert(run_id.clone(), cancel_tx);
    let vars = kiitos_automation::resolve_vars(&a.variables, &given);
    let sem = Arc::new(Semaphore::new(
        usize::try_from(a.concurrency.clamp(1, 64)).unwrap_or(4),
    ));
    let failed_flag = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let rid = run_id.clone();
    tauri::async_runtime::spawn(async move {
        let mut tasks = Vec::new();
        for host_id in host_ids {
            let (state, a, vars, sem, rid, mut cancel, failed_flag) = (
                state.clone(),
                a.clone(),
                vars.clone(),
                sem.clone(),
                rid.clone(),
                cancel_rx.clone(),
                failed_flag.clone(),
            );
            tasks.push(tauri::async_runtime::spawn(async move {
                let _p = sem.acquire_owned().await;
                let name = state.db.get_host(&host_id).await.map(|h| h.name).unwrap_or_else(|_| host_id.clone());
                if *cancel.borrow() || (a.stop_on_error && failed_flag.load(std::sync::atomic::Ordering::Relaxed)) {
                    let _ = state.db.upsert_run_host(&rid, &host_id, &name, "cancelled", None, "", None, Some(now_ms())).await;
                    let _ = state.app.emit("automation://host", RunHostStatus { run_id: rid.clone(), host_id, host_name: name, status: "cancelled".into(), exit_code: None });
                    return false;
                }
                let started = now_ms();
                let _ = state.db.upsert_run_host(&rid, &host_id, &name, "running", None, "", Some(started), None).await;
                let _ = state.app.emit("automation://host", RunHostStatus { run_id: rid.clone(), host_id: host_id.clone(), host_name: name.clone(), status: "running".into(), exit_code: None });
                let output = Arc::new(std::sync::Mutex::new(String::new()));
                let (app, out2, rid2, hid2) = (state.app.clone(), output.clone(), rid.clone(), host_id.clone());
                let log = move |s: &str| {
                    if let Ok(mut o) = out2.lock()
                        && o.len() < MAX_OUTPUT
                    {
                        o.push_str(s);
                    }
                    let _ = app.emit("automation://output", RunOutput { run_id: rid2.clone(), host_id: hid2.clone(), chunk: s.to_string() });
                };
                let ops = SshOps { state: state.clone(), host_id: host_id.clone(), host_name: name.clone() };
                let outcome = tokio::select! {
                    o = kiitos_automation::run_steps(&ops, &a.steps, &vars, &log) => Some(o),
                    _ = async { while !*cancel.borrow() { if cancel.changed().await.is_err() { std::future::pending::<()>().await; } } } => None,
                };
                let (status, code) = match outcome {
                    Some(HostOutcome::Ok) => ("ok", Some(0)),
                    Some(HostOutcome::Failed { exit_code, reason, .. }) => {
                        log(&format!("\n✗ {reason}\n"));
                        ("failed", exit_code.map(i64::from))
                    }
                    None => ("cancelled", None),
                };
                if status == "failed" {
                    failed_flag.store(true, std::sync::atomic::Ordering::Relaxed);
                }
                let text = output.lock().map(|o| o.clone()).unwrap_or_default();
                let _ = state.db.upsert_run_host(&rid, &host_id, &name, status, code, &text, Some(started), Some(now_ms())).await;
                let _ = state.app.emit("automation://host", RunHostStatus { run_id: rid.clone(), host_id, host_name: name, status: status.into(), exit_code: code });
                status == "ok"
            }));
        }
        let mut all_ok = true;
        for t in tasks {
            all_ok &= t.await.unwrap_or(false);
        }
        let cancelled = state
            .runs
            .cancel
            .lock()
            .await
            .remove(&rid)
            .is_some_and(|c| *c.borrow());
        let status = if cancelled {
            "cancelled"
        } else if all_ok {
            "ok"
        } else {
            "failed"
        };
        let _ = state.db.finish_run(&rid, status).await;
        let _ = state.app.emit(
            "automation://run",
            RunFinished {
                run_id: rid.clone(),
                automation_id: a.id.clone(),
                status: status.into(),
            },
        );
        let notify = match a.notify.as_str() {
            "always" => true,
            "errors" => status != "ok",
            _ => false,
        };
        if notify {
            let text = match status {
                "ok" => kiitos_i18n::t!("automation.ok", name = a.name),
                "cancelled" => kiitos_i18n::t!("automation.cancelled", name = a.name),
                _ => kiitos_i18n::t!("automation.failed", name = a.name),
            };
            crate::monitoring::native(&state, "Kiitos", &text);
        }
    });
    Ok(run_id)
}

#[tauri::command]
pub async fn automation_run(
    state: S<'_>,
    id: String,
    variables: BTreeMap<String, String>,
) -> AppResult<String> {
    state.vault().await?;
    let a = state.db.get_automation(&id).await?;
    // Same rule as the scheduler: admitted before the module is turned off,
    // or not at all.
    let settings = state.settings.read().await;
    if !settings.module_enabled(crate::settings::AUTOMATIONS) {
        return Err(AppError::coded("invalid", "automations are turned off"));
    }
    start_run(state.inner().clone(), a, variables, "manual").await
}

#[tauri::command]
pub async fn automation_cancel(state: S<'_>, run_id: String) -> AppResult<()> {
    if let Some(c) = state.runs.cancel.lock().await.get(&run_id) {
        let _ = c.send(true);
    }
    Ok(())
}

#[tauri::command]
pub async fn automation_runs(
    state: S<'_>,
    automation_id: Option<String>,
    limit: Option<i64>,
) -> AppResult<Vec<AutomationRun>> {
    state.vault().await?;
    Ok(state
        .db
        .list_runs(automation_id.as_deref(), limit.unwrap_or(50))
        .await?)
}

#[tauri::command]
pub async fn automation_run_hosts(state: S<'_>, run_id: String) -> AppResult<Vec<RunHost>> {
    state.vault().await?;
    Ok(state.db.run_hosts(&run_id).await?)
}

/// Moves every schedule to the present without running or recording anything.
pub async fn skip_until_now(state: &AppState) -> AppResult<()> {
    let now = now_ms();
    for a in state.db.list_automations().await? {
        state.db.set_last_scheduled(&a.id, now).await?;
    }
    Ok(())
}

/// Scheduler: on-time runs execute; older ones follow the missed-run policy.
pub fn spawn_scheduler(state: Arc<AppState>) {
    tauri::async_runtime::spawn(async move {
        loop {
            tokio::time::sleep(Duration::from_secs(20)).await;
            // Scheduled runs need credentials: only while unlocked.
            if state.vault_if_unlocked().await.is_none() {
                continue;
            }
            // Held for the whole pass, from reading the schedules to admitting
            // the runs: saving the settings waits, so nothing starts once
            // turning the module off has finished, and turning it on again
            // never meets schedules read before that.
            let settings = state.settings.read().await;
            if !settings.module_enabled(crate::settings::AUTOMATIONS) {
                continue;
            }
            let Ok(list) = state.db.list_automations().await else {
                continue;
            };
            let now = now_ms();
            for a in list.into_iter().filter(|a| a.enabled) {
                let Some(expr) = a.schedule.clone() else {
                    continue;
                };
                let last = a.last_scheduled_at.unwrap_or(now);
                let Ok(due) = kiitos_automation::due_runs(&expr, last, now, 200_000) else {
                    continue;
                };
                if due.is_empty() {
                    continue;
                }
                let _ = state.db.set_last_scheduled(&a.id, now).await;
                let (on_time, missed): (Vec<i64>, Vec<i64>) =
                    due.into_iter().partition(|t| now - t <= 90_000);
                // Only the most recent misses are recorded.
                for t in missed.iter().rev().take(50) {
                    let _ = state.db.record_missed_run(&a.id, *t).await;
                }
                let trigger = if !on_time.is_empty() {
                    Some("schedule")
                } else if !missed.is_empty() && a.missed_run_policy == "run_once" {
                    Some("missed")
                } else {
                    None
                };
                if let Some(trigger) = trigger
                    && let Err(e) =
                        start_run(state.clone(), a.clone(), BTreeMap::new(), trigger).await
                {
                    tracing::warn!("scheduled automation {} failed to start: {e}", a.name);
                }
            }
        }
    });
}
