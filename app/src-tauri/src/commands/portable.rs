//! Import/export. File dialogs run on the Rust side so the interface never
//! handles arbitrary paths.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

use kiitos_core::hosts::{ForwardKind, GroupInput, HostInput, PortForwardInput};
use kiitos_portable::csv_import::{self, CsvHost, CsvParse};
use kiitos_portable::export::{self, Section};
use kiitos_portable::ssh_config::{self, SshConfigHost, SshConfigParse};
use kiitos_portable::{ConflictStrategy, ImportReport};
use serde::Serialize;
use tauri::State;
use tauri_plugin_dialog::DialogExt;
use ts_rs::TS;

use crate::error::{AppError, AppResult};
use crate::state::AppState;

type S<'a> = State<'a, Arc<AppState>>;

const MAX_IMPORT_BYTES: u64 = 10 * 1024 * 1024;

pub async fn pick_open(app: &tauri::AppHandle, name: &str, exts: &[&str]) -> Option<PathBuf> {
    let (tx, rx) = tokio::sync::oneshot::channel();
    let mut d = app.dialog().file();
    if !exts.is_empty() {
        d = d.add_filter(name, exts);
    }
    d.pick_file(move |f| {
        let _ = tx.send(f.and_then(|p| p.into_path().ok()));
    });
    rx.await.ok().flatten()
}

pub async fn pick_save(
    app: &tauri::AppHandle,
    default_name: &str,
    name: &str,
    exts: &[&str],
) -> Option<PathBuf> {
    let (tx, rx) = tokio::sync::oneshot::channel();
    app.dialog()
        .file()
        .set_file_name(default_name)
        .add_filter(name, exts)
        .save_file(move |f| {
            let _ = tx.send(f.and_then(|p| p.into_path().ok()));
        });
    rx.await.ok().flatten()
}

pub async fn read_limited(path: &std::path::Path) -> AppResult<String> {
    let meta = tokio::fs::metadata(path).await?;
    if meta.len() > MAX_IMPORT_BYTES {
        return Err(AppError::coded("too_large", "file too large"));
    }
    Ok(tokio::fs::read_to_string(path).await?)
}

fn home() -> Option<PathBuf> {
    directories::BaseDirs::new().map(|b| b.home_dir().to_path_buf())
}

fn expand_tilde(p: &str) -> PathBuf {
    match (p.strip_prefix("~/"), home()) {
        (Some(rest), Some(h)) => h.join(rest),
        _ => PathBuf::from(p),
    }
}

// ------------------------------------------------------------------ export

#[tauri::command]
pub async fn export_to_file(
    state: S<'_>,
    app: tauri::AppHandle,
    sections: Vec<Section>,
) -> AppResult<Option<String>> {
    state.vault().await?;
    let file = export::export(&state.db, &sections, &state.app_version).await?;
    let date = kiitos_core::date_ymd(kiitos_core::now_ms());
    let Some(path) = pick_save(&app, &format!("kiitos-{date}.json"), "Kiitos", &["json"]).await
    else {
        return Ok(None);
    };
    let text =
        serde_json::to_string_pretty(&file).map_err(|e| AppError::coded("json", e.to_string()))?;
    tokio::fs::write(&path, text).await?;
    Ok(Some(path.display().to_string()))
}

// ------------------------------------------------------------------ kiitos json

#[derive(Serialize, TS)]
#[ts(export)]
pub struct PickedFile {
    pub name: String,
    pub text: String,
}

/// Opens a file chosen by the user and returns its text.
#[tauri::command]
pub async fn import_pick_file(
    state: S<'_>,
    app: tauri::AppHandle,
    kind: String,
) -> AppResult<Option<PickedFile>> {
    state.vault().await?;
    let (label, exts): (&str, &[&str]) = match kind.as_str() {
        "kiitos" => ("Kiitos", &["json"]),
        "csv" => ("CSV", &["csv", "txt"]),
        _ => ("", &[]),
    };
    let Some(path) = pick_open(&app, label, exts).await else {
        return Ok(None);
    };
    let text = read_limited(&path).await?;
    Ok(Some(PickedFile {
        name: path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default(),
        text,
    }))
}

#[tauri::command]
pub async fn import_kiitos(
    state: S<'_>,
    text: String,
    strategy: ConflictStrategy,
    dry_run: bool,
) -> AppResult<ImportReport> {
    let v = state.vault().await?;
    let file = export::parse(&text)?;
    Ok(export::import(&state.db, &v, &file, strategy, dry_run).await?)
}

// ------------------------------------------------------------------ ssh config

#[tauri::command]
pub async fn import_ssh_config_read(
    state: S<'_>,
    app: tauri::AppHandle,
    pick: bool,
) -> AppResult<Option<SshConfigParse>> {
    state.vault().await?;
    let path = if pick {
        match pick_open(&app, "", &[]).await {
            Some(p) => p,
            None => return Ok(None),
        }
    } else {
        home()
            .map(|h| h.join(".ssh").join("config"))
            .ok_or_else(|| AppError::coded("not_found", "home"))?
    };
    if !path.exists() {
        return Err(AppError::coded("not_found", path.display().to_string()));
    }
    Ok(Some(ssh_config::parse(&read_limited(&path).await?)))
}

async fn import_key_file(
    state: &AppState,
    path: &str,
    report: &mut ImportReport,
) -> Option<String> {
    let p = expand_tilde(path);
    let text = match read_limited(&p).await {
        Ok(t) => t,
        Err(_) => {
            report
                .warnings
                .push(kiitos_i18n::t!("portable.key_unreadable", path = path));
            return None;
        }
    };
    let passphrase = if kiitos_ssh::keys::needs_passphrase(&text) {
        let answer = state
            .ask(
                "ssh://credential",
                serde_json::json!({ "what": "passphrase", "host": path, "username": "" }),
                std::time::Duration::from_secs(300),
            )
            .await;
        match answer {
            Some(crate::state::PromptAnswer::Secret { value: Some(v), .. }) => {
                Some(zeroize::Zeroizing::new(v))
            }
            _ => {
                report
                    .warnings
                    .push(kiitos_i18n::t!("portable.key_skipped", path = path));
                return None;
            }
        }
    } else {
        None
    };
    let parsed =
        match kiitos_ssh::keys::parse_private(&text, passphrase.as_ref().map(|p| p.as_str())) {
            Ok(k) => k,
            Err(e) => {
                report.warnings.push(format!(
                    "{}: {e}",
                    kiitos_i18n::t!("portable.key", name = path)
                ));
                return None;
            }
        };
    if let Ok(Some(existing)) = state
        .db
        .find_key_by_fingerprint(&parsed.info.fingerprint_sha256)
        .await
    {
        return Some(existing.id);
    }
    let vault = state.vault().await.ok()?;
    let name = p
        .file_name()
        .map(|f| f.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.to_string());
    let bits = parsed.info.bits;
    match state
        .db
        .add_key(
            &vault,
            kiitos_core::keys::NewKey {
                name: &name,
                algorithm: &parsed.info.algorithm,
                bits,
                comment: &parsed.info.comment,
                fingerprint_sha256: &parsed.info.fingerprint_sha256,
                public_key: &parsed.info.public_key,
                private_openssh: &parsed.openssh_private,
                passphrase: None,
            },
        )
        .await
    {
        Ok(k) => {
            report
                .created
                .push(kiitos_i18n::t!("portable.key", name = name));
            Some(k.id)
        }
        Err(e) => {
            report.warnings.push(format!(
                "{}: {e}",
                kiitos_i18n::t!("portable.key", name = name)
            ));
            None
        }
    }
}

#[tauri::command]
pub async fn import_ssh_config_apply(
    state: S<'_>,
    hosts: Vec<SshConfigHost>,
    import_keys: bool,
    group_id: Option<String>,
) -> AppResult<ImportReport> {
    let v = state.vault().await?;
    let mut report = ImportReport::default();
    let existing = state.db.list_hosts().await?;
    let mut by_alias: HashMap<String, String> = existing
        .iter()
        .map(|h| (h.name.to_lowercase(), h.id.clone()))
        .collect();
    let mut created: Vec<(String, &SshConfigHost)> = Vec::new();
    for h in &hosts {
        if by_alias.contains_key(&h.alias.to_lowercase()) {
            report.skipped.push(format!("host {}", h.alias));
            continue;
        }
        let key_id = if import_keys {
            let mut found = None;
            for f in &h.identity_files {
                if let Some(id) = import_key_file(&state, f, &mut report).await {
                    found = Some(id);
                    break;
                }
            }
            found
        } else {
            None
        };
        let input = HostInput {
            group_id: group_id.clone(),
            name: h.alias.clone(),
            address: h.host_name.clone().unwrap_or_else(|| h.alias.clone()),
            port: h.port,
            username: h.user.clone(),
            auth_method: Some(if key_id.is_some() {
                kiitos_core::hosts::AuthMethod::Key
            } else {
                kiitos_core::hosts::AuthMethod::Agent
            }),
            key_id,
            agent_forwarding: h.forward_agent,
            ..Default::default()
        };
        let saved = state.db.save_host(&v, None, input).await?;
        report.created.push(format!("host {}", h.alias));
        by_alias.insert(h.alias.to_lowercase(), saved.id.clone());
        created.push((saved.id, h));
    }
    for (id, h) in &created {
        if let Some(j) = &h.proxy_jump {
            if j.contains(',')
                || j.contains('@')
                || j.split(',').next().is_some_and(|h| h.contains(':'))
            {
                report.warnings.push(kiitos_i18n::t!(
                    "portable.jump_partial",
                    host = h.alias,
                    jump = j
                ));
            }
            // Only the first hop of a ProxyJump list maps to Kiitos's model.
            let first = j
                .split(',')
                .next()
                .unwrap_or_default()
                .split('@')
                .next_back()
                .unwrap_or_default();
            let first = first.split(':').next().unwrap_or_default().to_lowercase();
            match by_alias.get(&first) {
                Some(jid) => {
                    let host = state.db.get_host(id).await?;
                    let mut input = export::host_to_input(host);
                    input.jump_host_id = Some(jid.clone());
                    if state.db.save_host(&v, Some(id), input).await.is_err() {
                        report
                            .warnings
                            .push(format!("{}: ProxyJump ignorado", h.alias));
                    }
                }
                None => report.warnings.push(kiitos_i18n::t!(
                    "portable.jump_missing",
                    host = h.alias,
                    jump = j
                )),
            }
        }
        for spec in &h.local_forwards {
            if let Some((bind, port, th, tp)) = ssh_config::parse_forward(spec) {
                let _ = state
                    .db
                    .save_forward(
                        None,
                        fwd(id, ForwardKind::Local, bind, port, Some(th), Some(tp)),
                    )
                    .await;
            }
        }
        for spec in &h.remote_forwards {
            if let Some((bind, port, th, tp)) = ssh_config::parse_forward(spec) {
                let _ = state
                    .db
                    .save_forward(
                        None,
                        fwd(id, ForwardKind::Remote, bind, port, Some(th), Some(tp)),
                    )
                    .await;
            }
        }
        for spec in &h.dynamic_forwards {
            if let Some((bind, port)) = ssh_config::parse_dynamic(spec) {
                let _ = state
                    .db
                    .save_forward(None, fwd(id, ForwardKind::Dynamic, bind, port, None, None))
                    .await;
            }
        }
    }
    Ok(report)
}

fn fwd(
    host: &str,
    kind: ForwardKind,
    bind: String,
    port: i64,
    th: Option<String>,
    tp: Option<i64>,
) -> PortForwardInput {
    PortForwardInput {
        host_id: host.to_string(),
        kind,
        bind_address: Some(bind),
        bind_port: port,
        target_host: th,
        target_port: tp,
        auto_start: false,
    }
}

// ------------------------------------------------------------------ csv

#[tauri::command]
pub fn csv_template() -> String {
    csv_import::TEMPLATE.to_string()
}

#[tauri::command]
pub async fn csv_template_save(app: tauri::AppHandle) -> AppResult<Option<String>> {
    let Some(path) = pick_save(&app, "kiitos-hosts.csv", "CSV", &["csv"]).await else {
        return Ok(None);
    };
    tokio::fs::write(&path, csv_import::TEMPLATE).await?;
    Ok(Some(path.display().to_string()))
}

#[tauri::command]
pub async fn import_csv_parse(state: S<'_>, text: String) -> AppResult<CsvParse> {
    state.vault().await?;
    Ok(csv_import::parse(&text)?)
}

#[tauri::command]
pub async fn import_csv_apply(
    state: S<'_>,
    hosts: Vec<CsvHost>,
    strategy: ConflictStrategy,
) -> AppResult<ImportReport> {
    let v = state.vault().await?;
    let mut report = ImportReport::default();
    let mut groups = state.db.list_groups().await?;
    let mut existing = state.db.list_hosts().await?;
    for h in hosts {
        // Find or create each level of the group path.
        let mut parent: Option<String> = None;
        for name in &h.group_path {
            let found = groups
                .iter()
                .find(|g| g.parent_id == parent && g.name.eq_ignore_ascii_case(name))
                .map(|g| g.id.clone());
            parent = Some(match found {
                Some(id) => id,
                None => {
                    let g = state
                        .db
                        .create_group(GroupInput {
                            parent_id: parent.clone(),
                            name: name.clone(),
                            ..Default::default()
                        })
                        .await?;
                    report
                        .created
                        .push(kiitos_i18n::t!("portable.group", name = name));
                    let id = g.id.clone();
                    groups.push(g);
                    id
                }
            });
        }
        let dup = existing.iter().find(|e| {
            e.name.eq_ignore_ascii_case(&h.name) && e.address.eq_ignore_ascii_case(&h.address)
        });
        let label = format!("host {} ({})", h.name, h.address);
        let input = HostInput {
            group_id: parent,
            name: h.name.clone(),
            address: h.address.clone(),
            port: h.port,
            username: h.username.clone(),
            tags: h.tags.clone(),
            ..Default::default()
        };
        match (dup, strategy) {
            (Some(_), ConflictStrategy::Skip) => report.skipped.push(label),
            (Some(e), ConflictStrategy::Replace) => {
                let mut merged = export::host_to_input(e.clone());
                merged.group_id = input.group_id;
                merged.port = input.port;
                merged.username = input.username;
                merged.tags = input.tags;
                state.db.save_host(&v, Some(&e.id), merged).await?;
                report.updated.push(label);
            }
            _ => {
                let created = state.db.save_host(&v, None, input).await?;
                existing.push(created);
                report.created.push(label.clone());
                report.needs_secret.push(label);
            }
        }
    }
    Ok(report)
}

// ------------------------------------------------------------------ known_hosts

#[derive(Serialize, TS)]
#[ts(export)]
pub struct KnownHostsImport {
    pub added: u32,
    pub existing: u32,
    pub hashed: u32,
    pub invalid: u32,
}

#[tauri::command]
pub async fn import_known_hosts(
    state: S<'_>,
    app: tauri::AppHandle,
    pick: bool,
) -> AppResult<Option<KnownHostsImport>> {
    state.vault().await?;
    let path = if pick {
        match pick_open(&app, "", &[]).await {
            Some(p) => p,
            None => return Ok(None),
        }
    } else {
        home()
            .map(|h| h.join(".ssh").join("known_hosts"))
            .ok_or_else(|| AppError::coded("not_found", "home"))?
    };
    if !path.exists() {
        return Err(AppError::coded("not_found", path.display().to_string()));
    }
    let parsed = kiitos_portable::known_hosts::parse(&read_limited(&path).await?);
    let mut out = KnownHostsImport {
        added: 0,
        existing: 0,
        hashed: u32::try_from(parsed.hashed).unwrap_or(u32::MAX),
        invalid: u32::try_from(parsed.invalid).unwrap_or(u32::MAX),
    };
    for (pattern, kt, fp, pk) in parsed.entries {
        if state.db.add_known_host(&pattern, &kt, &fp, &pk).await? {
            out.added += 1;
        } else {
            out.existing += 1;
        }
    }
    Ok(Some(out))
}
