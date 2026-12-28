//! Versioned Kiitos JSON export/import.

use std::collections::{BTreeMap, HashMap};

use kiitos_core::Db;
use kiitos_core::hosts::{
    AuthMethod, ForwardKind, GroupInput, HostInput, IdentityInput, PortForwardInput,
};
use kiitos_vault::UnlockedVault;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{ConflictStrategy, ImportReport, PortableError, Result};

pub const FORMAT: &str = "kiitos-export";
pub const SCHEMA: u32 = 1;

/// Sections the user can choose when exporting.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum Section {
    Groups,
    Hosts,
    Identities,
    PortForwards,
    Monitors,
    Snippets,
    Automations,
    ZabbixServers,
    /// Remote desktops and their mosaics.
    Desktops,
    MinecraftServers,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct KeyRef {
    pub name: String,
    pub fingerprint: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ExGroup {
    pub id: String,
    pub parent: Option<String>,
    pub name: String,
    pub color: Option<String>,
    pub sort: i64,
    pub default_port: Option<i64>,
    pub default_username: Option<String>,
    pub default_identity: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ExIdentity {
    pub id: String,
    pub name: String,
    pub username: String,
    pub auth_method: AuthMethod,
    pub key: Option<KeyRef>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ExHost {
    pub id: String,
    pub group: Option<String>,
    pub name: String,
    pub address: String,
    pub port: Option<i64>,
    pub username: Option<String>,
    pub auth_method: Option<AuthMethod>,
    pub identity: Option<String>,
    pub key: Option<KeyRef>,
    pub jump_host: Option<String>,
    #[serde(default)]
    pub agent_forwarding: bool,
    pub keepalive_secs: Option<i64>,
    #[serde(default)]
    pub env: BTreeMap<String, String>,
    pub startup_command: Option<String>,
    pub color: Option<String>,
    #[serde(default)]
    pub notes: String,
    #[serde(default)]
    pub favorite: bool,
    pub os_hint: Option<String>,
    #[serde(default)]
    pub tags: Vec<String>,
    /// Informative: the host used a password that was not exported.
    #[serde(default)]
    pub had_password: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ExForward {
    pub host: String,
    pub kind: ForwardKind,
    pub bind_address: String,
    pub bind_port: i64,
    pub target_host: Option<String>,
    pub target_port: Option<i64>,
    #[serde(default)]
    pub auto_start: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Sections {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub groups: Option<Vec<ExGroup>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub identities: Option<Vec<ExIdentity>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hosts: Option<Vec<ExHost>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub port_forwards: Option<Vec<ExForward>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub monitors: Option<Vec<ExMonitor>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub snippets: Option<Vec<ExSnippet>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub automations: Option<Vec<ExAutomation>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub zabbix_servers: Option<Vec<ExZabbixServer>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub desktops: Option<Vec<ExDesktop>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mosaics: Option<Vec<ExMosaic>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub minecraft_servers: Option<Vec<ExMinecraftServer>>,
}

/// Remote desktop without its password.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ExDesktop {
    pub id: String,
    pub name: String,
    pub host: Option<String>,
    pub mode: String,
    pub vnc_host: String,
    pub vnc_port: i64,
    pub quality: i64,
    pub compression: i64,
    #[serde(default)]
    pub had_password: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ExMosaic {
    pub name: String,
    pub columns: i64,
    pub quality: i64,
    pub compression: i64,
    /// Exported desktop ids in display order.
    pub desktops: Vec<String>,
}

/// Minecraft server without its RCON password or command history.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ExMinecraftServer {
    pub name: String,
    pub host: Option<String>,
    pub mode: String,
    pub rcon_host: String,
    pub rcon_port: i64,
    #[serde(default)]
    pub server_dir: String,
    #[serde(default)]
    pub log_path: String,
    #[serde(default)]
    pub log_sudo: bool,
    #[serde(default)]
    pub had_password: bool,
}

/// Monitor without its secret (community, password, headers).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ExMonitor {
    pub name: String,
    pub host: Option<String>,
    pub group_name: Option<String>,
    pub config: serde_json::Value,
    pub interval_secs: i64,
    pub timeout_secs: i64,
    pub retries: i64,
    pub retry_interval_secs: i64,
    pub enabled: bool,
    pub reminder_minutes: Option<i64>,
    #[serde(default)]
    pub had_secret: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ExSnippet {
    pub name: String,
    pub script: String,
    pub shell: String,
    pub variables: Vec<kiitos_core::automations::Variable>,
    pub tags: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ExAutomation {
    pub name: String,
    pub description: String,
    pub targets: kiitos_core::automations::Targets,
    pub variables: Vec<kiitos_core::automations::Variable>,
    pub steps: Vec<kiitos_core::automations::Step>,
    pub schedule: Option<String>,
    pub missed_run_policy: String,
    pub concurrency: i64,
    pub stop_on_error: bool,
    pub notify: String,
    pub enabled: bool,
}

/// Zabbix server without its token.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ExZabbixServer {
    pub name: String,
    pub url: String,
    pub verify_tls: bool,
    pub poll_interval_secs: i64,
    pub min_severity_notify: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExportFile {
    pub format: String,
    pub schema: u32,
    pub exported_at: String,
    pub app_version: String,
    pub sections: Sections,
}

async fn key_refs(db: &Db) -> Result<HashMap<String, KeyRef>> {
    let rows = db.key_refs().await?;
    Ok(rows
        .into_iter()
        .map(|(id, name, fp)| {
            (
                id,
                KeyRef {
                    name,
                    fingerprint: fp,
                },
            )
        })
        .collect())
}

/// Builds the export file with the chosen sections.
pub async fn export(db: &Db, sections: &[Section], app_version: &str) -> Result<ExportFile> {
    let want = |s: Section| sections.contains(&s);
    let keys = key_refs(db).await?;
    let mut out = Sections::default();
    if want(Section::Groups) {
        out.groups = Some(
            db.list_groups()
                .await?
                .into_iter()
                .map(|g| ExGroup {
                    id: g.id,
                    parent: g.parent_id,
                    name: g.name,
                    color: g.color,
                    sort: g.sort,
                    default_port: g.default_port,
                    default_username: g.default_username,
                    default_identity: g.default_identity_id,
                })
                .collect(),
        );
    }
    if want(Section::Identities) {
        out.identities = Some(
            db.list_identities()
                .await?
                .into_iter()
                .map(|i| ExIdentity {
                    id: i.id,
                    name: i.name,
                    username: i.username,
                    auth_method: i.auth_method,
                    key: i.key_id.and_then(|k| keys.get(&k).cloned()),
                })
                .collect(),
        );
    }
    if want(Section::Hosts) {
        out.hosts = Some(
            db.list_hosts()
                .await?
                .into_iter()
                .map(|h| ExHost {
                    id: h.id,
                    group: h.group_id,
                    name: h.name,
                    address: h.address,
                    port: h.port,
                    username: h.username,
                    auth_method: h.auth_method,
                    identity: h.identity_id,
                    key: h.key_id.and_then(|k| keys.get(&k).cloned()),
                    jump_host: h.jump_host_id,
                    agent_forwarding: h.agent_forwarding,
                    keepalive_secs: h.keepalive_secs,
                    env: h.env,
                    startup_command: h.startup_command,
                    color: h.color,
                    notes: h.notes,
                    favorite: h.favorite,
                    os_hint: h.os_hint,
                    tags: h.tags,
                    had_password: h.has_password,
                })
                .collect(),
        );
    }
    if want(Section::Monitors) {
        out.monitors = Some(
            db.list_monitors()
                .await?
                .into_iter()
                .map(|m| ExMonitor {
                    name: m.name,
                    host: m.host_id,
                    group_name: m.group_name,
                    config: m.config,
                    interval_secs: m.interval_secs,
                    timeout_secs: m.timeout_secs,
                    retries: m.retries,
                    retry_interval_secs: m.retry_interval_secs,
                    enabled: m.enabled,
                    reminder_minutes: m.reminder_minutes,
                    had_secret: m.has_secret,
                })
                .collect(),
        );
    }
    if want(Section::Snippets) {
        out.snippets = Some(
            db.list_snippets()
                .await?
                .into_iter()
                .map(|s| ExSnippet {
                    name: s.name,
                    script: s.script,
                    shell: s.shell,
                    variables: s.variables,
                    tags: s.tags,
                })
                .collect(),
        );
    }
    if want(Section::Automations) {
        out.automations = Some(
            db.list_automations()
                .await?
                .into_iter()
                .map(|a| ExAutomation {
                    name: a.name,
                    description: a.description,
                    targets: a.targets,
                    variables: a.variables,
                    steps: a.steps,
                    schedule: a.schedule,
                    missed_run_policy: a.missed_run_policy,
                    concurrency: a.concurrency,
                    stop_on_error: a.stop_on_error,
                    notify: a.notify,
                    enabled: a.enabled,
                })
                .collect(),
        );
    }
    if want(Section::ZabbixServers) {
        out.zabbix_servers = Some(
            db.list_zabbix_servers()
                .await?
                .into_iter()
                .map(|z| ExZabbixServer {
                    name: z.name,
                    url: z.url,
                    verify_tls: z.verify_tls,
                    poll_interval_secs: z.poll_interval_secs,
                    min_severity_notify: z.min_severity_notify,
                })
                .collect(),
        );
    }
    if want(Section::Desktops) {
        out.desktops = Some(
            db.vnc_desktops()
                .await?
                .into_iter()
                .map(|d| ExDesktop {
                    had_password: d.has_password(),
                    id: d.id,
                    name: d.name,
                    host: d.host_id,
                    mode: d.mode,
                    vnc_host: d.vnc_host,
                    vnc_port: d.vnc_port,
                    quality: d.quality,
                    compression: d.compression,
                })
                .collect(),
        );
        out.mosaics = Some(
            db.vnc_mosaics()
                .await?
                .into_iter()
                .map(|m| ExMosaic {
                    name: m.name,
                    columns: m.columns,
                    quality: m.quality,
                    compression: m.compression,
                    desktops: m.desktops,
                })
                .collect(),
        );
    }
    if want(Section::MinecraftServers) {
        out.minecraft_servers = Some(
            db.minecraft_servers()
                .await?
                .into_iter()
                .map(|m| ExMinecraftServer {
                    had_password: m.has_password(),
                    name: m.name,
                    host: m.host_id,
                    mode: m.mode,
                    rcon_host: m.rcon_host,
                    rcon_port: m.rcon_port,
                    server_dir: m.server_dir,
                    log_path: m.log_path,
                    log_sudo: m.log_sudo,
                })
                .collect(),
        );
    }
    if want(Section::PortForwards) {
        out.port_forwards = Some(
            db.list_forwards(None)
                .await?
                .into_iter()
                .map(|f| ExForward {
                    host: f.host_id,
                    kind: f.kind,
                    bind_address: f.bind_address,
                    bind_port: f.bind_port,
                    target_host: f.target_host,
                    target_port: f.target_port,
                    auto_start: f.auto_start,
                })
                .collect(),
        );
    }
    Ok(ExportFile {
        format: FORMAT.into(),
        schema: SCHEMA,
        exported_at: kiitos_core::rfc3339(kiitos_core::now_ms()),
        app_version: app_version.into(),
        sections: out,
    })
}

/// Parses and validates an export file.
pub fn parse(text: &str) -> Result<ExportFile> {
    let file: ExportFile = serde_json::from_str(text)?;
    if file.format != FORMAT {
        return Err(PortableError::Unsupported(file.format));
    }
    if file.schema > SCHEMA {
        return Err(PortableError::Unsupported(format!(
            "schema {}",
            file.schema
        )));
    }
    Ok(file)
}

fn group_path(groups: &[ExGroup], id: &str) -> String {
    let mut parts = Vec::new();
    let mut cur = Some(id.to_string());
    let mut guard = 0;
    while let Some(c) = cur {
        guard += 1;
        if guard > 64 {
            break;
        }
        match groups.iter().find(|g| g.id == c) {
            Some(g) => {
                parts.push(g.name.clone());
                cur = g.parent.clone();
            }
            None => break,
        }
    }
    parts.reverse();
    parts.join(" / ")
}

/// Imports (or, with `dry_run`, previews) an export file.
pub async fn import(
    db: &Db,
    vault: &UnlockedVault,
    file: &ExportFile,
    strategy: ConflictStrategy,
    dry_run: bool,
) -> Result<ImportReport> {
    let mut report = ImportReport::default();
    let s = &file.sections;
    let keys_by_fp: HashMap<String, String> = db
        .key_refs()
        .await?
        .into_iter()
        .map(|(id, _, fp)| (fp, id))
        .collect();
    let resolve_key =
        |k: &Option<KeyRef>, report: &mut ImportReport, who: &str| -> Option<String> {
            let k = k.as_ref()?;
            match keys_by_fp.get(&k.fingerprint) {
                Some(id) => Some(id.clone()),
                None => {
                    report.warnings.push(kiitos_i18n::t!(
                        "portable.key_missing",
                        item = who,
                        name = k.name,
                        fingerprint = k.fingerprint
                    ));
                    None
                }
            }
        };

    // Groups: matched by full path.
    let existing_groups = db.list_groups().await?;
    let existing_ex: Vec<ExGroup> = existing_groups
        .iter()
        .map(|g| ExGroup {
            id: g.id.clone(),
            parent: g.parent_id.clone(),
            name: g.name.clone(),
            color: None,
            sort: 0,
            default_port: None,
            default_username: None,
            default_identity: None,
        })
        .collect();
    let mut group_map: HashMap<String, String> = HashMap::new();
    let mut identity_map: HashMap<String, String> = HashMap::new();

    if let Some(ids) = &s.identities {
        let existing = db.list_identities().await?;
        for i in ids {
            let found = existing
                .iter()
                .find(|e| e.name.eq_ignore_ascii_case(&i.name));
            let input = IdentityInput {
                name: i.name.clone(),
                username: i.username.clone(),
                auth_method: Some(i.auth_method),
                key_id: resolve_key(&i.key, &mut report, &i.name),
                password: None,
                clear_password: false,
            };
            match (found, strategy) {
                (Some(e), ConflictStrategy::Skip) => {
                    report
                        .skipped
                        .push(kiitos_i18n::t!("portable.identity", name = i.name));
                    identity_map.insert(i.id.clone(), e.id.clone());
                }
                (Some(e), ConflictStrategy::Replace) => {
                    report
                        .updated
                        .push(kiitos_i18n::t!("portable.identity", name = i.name));
                    if !dry_run {
                        db.save_identity(vault, Some(&e.id), input).await?;
                    }
                    identity_map.insert(i.id.clone(), e.id.clone());
                }
                (found, _) => {
                    if found.is_some() {
                        report
                            .conflicts
                            .push(kiitos_i18n::t!("portable.identity", name = i.name));
                    }
                    report
                        .created
                        .push(kiitos_i18n::t!("portable.identity", name = i.name));
                    if !dry_run {
                        let new = db.save_identity(vault, None, input).await?;
                        identity_map.insert(i.id.clone(), new.id);
                    }
                }
            }
        }
    }

    if let Some(groups) = &s.groups {
        let mut order: Vec<&ExGroup> = groups.iter().collect();
        order.sort_by_key(|g| group_path(groups, &g.id).matches(" / ").count());
        for g in order {
            let path = group_path(groups, &g.id);
            let found = existing_ex
                .iter()
                .find(|e| group_path(&existing_ex, &e.id).eq_ignore_ascii_case(&path));
            if let Some(e) = found {
                group_map.insert(g.id.clone(), e.id.clone());
                if strategy != ConflictStrategy::Replace {
                    report
                        .skipped
                        .push(kiitos_i18n::t!("portable.group", name = path));
                    continue;
                }
                // Replace: restore the exported defaults, keep the position.
                report
                    .updated
                    .push(kiitos_i18n::t!("portable.group", name = path));
                if !dry_run {
                    let current = db.get_group(&e.id).await?;
                    db.update_group(
                        &e.id,
                        GroupInput {
                            parent_id: current.parent_id,
                            name: current.name,
                            color: g.color.clone(),
                            sort: Some(g.sort),
                            default_port: g.default_port,
                            default_username: g.default_username.clone(),
                            // No identity in the export clears it; a referenced one
                            // that this file does not carry keeps the current value.
                            default_identity_id: match &g.default_identity {
                                None => None,
                                Some(i) => {
                                    identity_map.get(i).cloned().or(current.default_identity_id)
                                }
                            },
                        },
                    )
                    .await?;
                }
                continue;
            }
            report
                .created
                .push(kiitos_i18n::t!("portable.group", name = path));
            if dry_run {
                group_map.insert(g.id.clone(), format!("dry:{}", g.id));
                continue;
            }
            let created = db
                .create_group(GroupInput {
                    parent_id: g.parent.as_ref().and_then(|p| group_map.get(p)).cloned(),
                    name: g.name.clone(),
                    color: g.color.clone(),
                    sort: Some(g.sort),
                    default_port: g.default_port,
                    default_username: g.default_username.clone(),
                    default_identity_id: g
                        .default_identity
                        .as_ref()
                        .and_then(|i| identity_map.get(i))
                        .cloned(),
                })
                .await?;
            group_map.insert(g.id.clone(), created.id);
        }
    }

    let mut host_map: HashMap<String, String> = HashMap::new();
    if let Some(hosts) = &s.hosts {
        let existing = db.list_hosts().await?;
        let mut jumps: Vec<(String, String)> = Vec::new();
        for h in hosts {
            let found = existing.iter().find(|e| {
                e.name.eq_ignore_ascii_case(&h.name) && e.address.eq_ignore_ascii_case(&h.address)
            });
            let label = format!("host {} ({})", h.name, h.address);
            let key_id = resolve_key(&h.key, &mut report, &h.name);
            let needs = h.had_password || (h.key.is_some() && key_id.is_none());
            let mut input = HostInput {
                group_id: h.group.as_ref().and_then(|g| group_map.get(g)).cloned(),
                name: h.name.clone(),
                address: h.address.clone(),
                port: h.port,
                username: h.username.clone(),
                auth_method: h.auth_method,
                identity_id: h
                    .identity
                    .as_ref()
                    .and_then(|i| identity_map.get(i))
                    .cloned(),
                key_id,
                password: None,
                clear_password: false,
                jump_host_id: None,
                agent_forwarding: h.agent_forwarding,
                keepalive_secs: h.keepalive_secs,
                env: h.env.clone(),
                startup_command: h.startup_command.clone(),
                terminal_profile_id: None,
                color: h.color.clone(),
                notes: h.notes.clone(),
                favorite: h.favorite,
                os_hint: h.os_hint.clone(),
                tags: h.tags.clone(),
            };
            let target = match (found, strategy) {
                (Some(e), ConflictStrategy::Skip) => {
                    report.skipped.push(label);
                    host_map.insert(h.id.clone(), e.id.clone());
                    None
                }
                (Some(e), ConflictStrategy::Replace) => {
                    // Sections missing from the file must not erase links.
                    if s.groups.is_none() {
                        input.group_id = e.group_id.clone();
                    }
                    if s.identities.is_none() {
                        input.identity_id = e.identity_id.clone();
                    }
                    if h.key.is_none() || input.key_id.is_none() {
                        input.key_id = input.key_id.take().or_else(|| e.key_id.clone());
                    }
                    report.updated.push(label.clone());
                    Some((Some(e.id.clone()), label))
                }
                (found, _) => {
                    if found.is_some() {
                        report.conflicts.push(label.clone());
                    }
                    report.created.push(label.clone());
                    Some((None, label))
                }
            };
            if let Some((id, label)) = target {
                if needs {
                    report.needs_secret.push(label);
                }
                if dry_run {
                    // Replaced hosts keep their id so the preview finds their tunnels.
                    let mapped = id.clone().unwrap_or_else(|| format!("dry:{}", h.id));
                    host_map.insert(h.id.clone(), mapped);
                } else {
                    let saved = db.save_host(vault, id.as_deref(), input).await?;
                    host_map.insert(h.id.clone(), saved.id.clone());
                    if let Some(j) = &h.jump_host {
                        jumps.push((saved.id, j.clone()));
                    }
                }
            }
        }
        for (host_id, jump_ref) in jumps {
            if let Some(j) = host_map.get(&jump_ref) {
                let mut current = db.get_host(&host_id).await?;
                current.jump_host_id = Some(j.clone());
                let input = host_to_input(current);
                if db.save_host(vault, Some(&host_id), input).await.is_err() {
                    report
                        .warnings
                        .push(kiitos_i18n::t!("portable.jump_ignored", host = host_id));
                }
            }
        }
    }

    if let Some(fwds) = &s.port_forwards {
        for f in fwds {
            // Tunnels-only files refer to hosts that may already exist here.
            let local = if host_map.contains_key(&f.host) {
                None
            } else {
                db.get_host(&f.host).await.ok().map(|h| h.id)
            };
            let Some(host_id) = host_map.get(&f.host).cloned().or(local) else {
                report.warnings.push(kiitos_i18n::t!(
                    "portable.tunnel_no_host",
                    address = format!("{}:{}", f.bind_address, f.bind_port)
                ));
                continue;
            };
            let label = kiitos_i18n::t!(
                "portable.tunnel",
                address = format!("{}:{}", f.bind_address, f.bind_port)
            );
            // An existing tunnel is skipped, or updated with Replace.
            let mut existing_id = None;
            if !host_id.starts_with("dry:") {
                let existing = db.list_forwards(Some(&host_id)).await?;
                if let Some(e) = existing.iter().find(|e| {
                    e.kind == f.kind
                        && e.bind_address == f.bind_address
                        && e.bind_port == f.bind_port
                }) {
                    if strategy != ConflictStrategy::Replace {
                        report.skipped.push(label);
                        continue;
                    }
                    existing_id = Some(e.id.clone());
                }
            }
            if existing_id.is_some() {
                report.updated.push(label);
            } else {
                report.created.push(label);
            }
            if !dry_run {
                db.save_forward(
                    existing_id.as_deref(),
                    PortForwardInput {
                        host_id,
                        kind: f.kind,
                        bind_address: Some(f.bind_address.clone()),
                        bind_port: f.bind_port,
                        target_host: f.target_host.clone(),
                        target_port: f.target_port,
                        auto_start: f.auto_start,
                    },
                )
                .await?;
            }
        }
    }
    import_extra(
        db,
        vault,
        file,
        strategy,
        dry_run,
        &host_map,
        &group_map,
        &mut report,
    )
    .await?;
    Ok(report)
}

/// Maps an exported host id; in a preview, hosts that would be created
/// count as found.
fn remap_host(id: &str, host_map: &HashMap<String, String>, dry_run: bool) -> Option<String> {
    host_map
        .get(id)
        .filter(|v| dry_run || !v.starts_with("dry:"))
        .cloned()
}

#[allow(clippy::too_many_arguments)]
async fn import_extra(
    db: &Db,
    vault: &UnlockedVault,
    file: &ExportFile,
    strategy: ConflictStrategy,
    dry_run: bool,
    host_map: &HashMap<String, String>,
    group_map: &HashMap<String, String>,
    report: &mut ImportReport,
) -> Result<()> {
    use kiitos_core::automations::{AutomationInput, SnippetInput, Targets};
    use kiitos_core::monitors::MonitorInput;
    use kiitos_core::zabbix::ZabbixServerInput;
    let s = &file.sections;
    // Hosts already in this database keep their ids across export/import.
    let existing_hosts: std::collections::HashSet<String> =
        db.list_hosts().await?.into_iter().map(|h| h.id).collect();
    let map_host = |id: &str| {
        remap_host(id, host_map, dry_run)
            .or_else(|| existing_hosts.contains(id).then(|| id.to_string()))
    };
    let existing_groups: std::collections::HashSet<String> =
        db.list_groups().await?.into_iter().map(|g| g.id).collect();

    if let Some(list) = &s.monitors {
        let existing = db.list_monitors().await?;
        for m in list {
            let found = existing
                .iter()
                .find(|e| e.name.eq_ignore_ascii_case(&m.name));
            let label = format!("monitor {}", m.name);
            if found.is_some() && strategy == ConflictStrategy::Skip {
                report.skipped.push(label);
                continue;
            }
            // Resolve references and validate before reporting anything.
            let mut config = m.config.clone();
            if let Some(h) = config
                .get("host_id")
                .and_then(|v| v.as_str())
                .map(str::to_string)
            {
                match map_host(&h) {
                    Some(new) => config["host_id"] = serde_json::Value::String(new),
                    None => {
                        report
                            .warnings
                            .push(kiitos_i18n::t!("portable.host_missing", item = label));
                        continue;
                    }
                }
            }
            let Ok(mut check) =
                serde_json::from_value::<kiitos_monitor::CheckConfig>(config.clone())
            else {
                report
                    .warnings
                    .push(kiitos_i18n::t!("portable.invalid", item = label));
                continue;
            };
            let id = match (found, strategy) {
                (Some(e), ConflictStrategy::Replace) => {
                    report.updated.push(label.clone());
                    Some(e.id.clone())
                }
                _ => {
                    report.created.push(label.clone());
                    None
                }
            };
            if m.had_secret {
                report.needs_secret.push(label.clone());
            }
            if dry_run {
                continue;
            }
            // Credentials written in a hand-edited file go to the vault.
            let secret = check.take_secret();
            let config = serde_json::to_value(&check)?;
            let (kind, target) = (check.kind().to_string(), check.target());
            db.save_monitor(
                vault,
                id.as_deref(),
                MonitorInput {
                    name: m.name.clone(),
                    host_id: m.host.as_deref().and_then(map_host),
                    group_name: m.group_name.clone(),
                    config,
                    secret,
                    clear_secret: false,
                    interval_secs: m.interval_secs.max(10),
                    timeout_secs: m.timeout_secs.max(1),
                    retries: m.retries.max(0),
                    retry_interval_secs: m.retry_interval_secs,
                    enabled: m.enabled,
                    reminder_minutes: m.reminder_minutes,
                    // Channels are local: keep the ones a replaced monitor had.
                    channel_ids: found.map(|e| e.channel_ids.clone()).unwrap_or_default(),
                    kind,
                    target,
                },
            )
            .await?;
        }
    }

    if let Some(list) = &s.snippets {
        let existing = db.list_snippets().await?;
        for sn in list {
            let found = existing
                .iter()
                .find(|e| e.name.eq_ignore_ascii_case(&sn.name));
            let label = format!("snippet {}", sn.name);
            let id = match (found, strategy) {
                (Some(_), ConflictStrategy::Skip) => {
                    report.skipped.push(label);
                    continue;
                }
                (Some(e), ConflictStrategy::Replace) => {
                    report.updated.push(label);
                    Some(e.id.clone())
                }
                _ => {
                    report.created.push(label);
                    None
                }
            };
            if !dry_run {
                db.save_snippet(
                    id.as_deref(),
                    SnippetInput {
                        name: sn.name.clone(),
                        script: sn.script.clone(),
                        shell: sn.shell.clone(),
                        variables: sn.variables.clone(),
                        tags: sn.tags.clone(),
                    },
                )
                .await?;
            }
        }
    }

    if let Some(list) = &s.automations {
        let existing = db.list_automations().await?;
        for a in list {
            let found = existing
                .iter()
                .find(|e| e.name.eq_ignore_ascii_case(&a.name));
            let label = kiitos_i18n::t!("portable.automation", name = a.name);
            let id = match (found, strategy) {
                (Some(_), ConflictStrategy::Skip) => {
                    report.skipped.push(label);
                    continue;
                }
                (Some(e), ConflictStrategy::Replace) => {
                    report.updated.push(label.clone());
                    Some(e.id.clone())
                }
                _ => {
                    report.created.push(label.clone());
                    None
                }
            };
            let targets = Targets {
                host_ids: a
                    .targets
                    .host_ids
                    .iter()
                    .filter_map(|h| map_host(h))
                    .collect(),
                group_ids: a
                    .targets
                    .group_ids
                    .iter()
                    .filter_map(|g| {
                        group_map
                            .get(g)
                            .cloned()
                            .filter(|v| dry_run || !v.starts_with("dry:"))
                            .or_else(|| existing_groups.contains(g).then(|| g.clone()))
                    })
                    .collect(),
                tags: a.targets.tags.clone(),
            };
            if targets.host_ids.len() + targets.group_ids.len()
                < a.targets.host_ids.len() + a.targets.group_ids.len()
            {
                report.warnings.push(format!(
                    "{label}: algunos destinos no existen y se omitieron"
                ));
            }
            if !dry_run {
                let saved = db
                    .save_automation(
                        id.as_deref(),
                        AutomationInput {
                            name: a.name.clone(),
                            description: a.description.clone(),
                            targets,
                            variables: a.variables.clone(),
                            steps: a.steps.clone(),
                            schedule: a.schedule.clone(),
                            missed_run_policy: a.missed_run_policy.clone(),
                            concurrency: a.concurrency,
                            stop_on_error: a.stop_on_error,
                            notify: a.notify.clone(),
                            enabled: a.enabled,
                        },
                    )
                    .await?;
                if saved.last_scheduled_at.is_none() {
                    // Like the editor: schedules count from the import time.
                    db.set_last_scheduled(&saved.id, kiitos_core::now_ms())
                        .await?;
                }
            }
        }
    }

    if let Some(list) = &s.zabbix_servers {
        let existing = db.list_zabbix_servers().await?;
        for z in list {
            let found = existing.iter().find(|e| e.url.eq_ignore_ascii_case(&z.url));
            let label = format!("Zabbix {}", z.name);
            let id = match (found, strategy) {
                (Some(_), ConflictStrategy::Skip) => {
                    report.skipped.push(label);
                    continue;
                }
                (Some(e), ConflictStrategy::Replace) => {
                    report.updated.push(label.clone());
                    Some(e.id.clone())
                }
                _ => {
                    report.created.push(label.clone());
                    report.needs_secret.push(label.clone());
                    None
                }
            };
            if !dry_run {
                db.save_zabbix_server(
                    vault,
                    id.as_deref(),
                    ZabbixServerInput {
                        name: z.name.clone(),
                        url: z.url.clone(),
                        token: None,
                        verify_tls: z.verify_tls,
                        poll_interval_secs: z.poll_interval_secs,
                        min_severity_notify: z.min_severity_notify,
                    },
                    None,
                )
                .await?;
            }
        }
    }
    import_desktops(db, vault, s, strategy, dry_run, &map_host, report).await?;
    import_minecraft(db, vault, s, strategy, dry_run, &map_host, report).await
}

/// Local host of an imported item; `Err` when it is missing but needed (SSH
/// tunnel).
fn item_host(
    host: Option<&str>,
    mode: &str,
    map_host: &(dyn Fn(&str) -> Option<String> + Sync),
) -> std::result::Result<Option<String>, ()> {
    let mapped = host.and_then(map_host);
    if mode == "ssh" && mapped.is_none() {
        return Err(());
    }
    Ok(mapped)
}

/// Desktops match by name **and** destination: replacing one never points a
/// password stored here at another address.
async fn import_desktops(
    db: &Db,
    vault: &UnlockedVault,
    s: &Sections,
    strategy: ConflictStrategy,
    dry_run: bool,
    map_host: &(dyn Fn(&str) -> Option<String> + Sync),
    report: &mut ImportReport,
) -> Result<()> {
    use kiitos_core::vnc::{VncDesktopInput, VncMosaicInput};
    let existing = db.vnc_desktops().await?;
    // Exported desktop id → local id, for the mosaics.
    let mut ids: HashMap<&str, String> = HashMap::new();
    for d in s.desktops.iter().flatten() {
        let label = kiitos_i18n::t!("portable.desktop", name = d.name);
        let Ok(host_id) = item_host(d.host.as_deref(), &d.mode, map_host) else {
            report
                .warnings
                .push(kiitos_i18n::t!("portable.host_missing", item = label));
            continue;
        };
        let input = VncDesktopInput {
            name: d.name.clone(),
            host_id: host_id.clone(),
            mode: d.mode.clone(),
            vnc_host: d.vnc_host.clone(),
            vnc_port: d.vnc_port,
            password: None,
            quality: d.quality,
            compression: d.compression,
        };
        // Checked before reporting, so the preview tells the same as the import.
        if input.validate().is_err() {
            report
                .warnings
                .push(kiitos_i18n::t!("portable.invalid", item = label));
            continue;
        }
        let found = existing.iter().find(|e| {
            e.name.eq_ignore_ascii_case(&d.name)
                && e.mode == d.mode
                && e.host_id == host_id
                && e.vnc_host.eq_ignore_ascii_case(&d.vnc_host)
                && e.vnc_port == d.vnc_port
        });
        let id = match (found, strategy) {
            (Some(e), ConflictStrategy::Skip) => {
                report.skipped.push(label);
                ids.insert(&d.id, e.id.clone());
                continue;
            }
            (Some(e), ConflictStrategy::Replace) => {
                report.updated.push(label.clone());
                Some(e.id.clone())
            }
            _ => {
                report.created.push(label.clone());
                None
            }
        };
        if d.had_password && !(id.is_some() && found.is_some_and(|e| e.has_password())) {
            report.needs_secret.push(label);
        }
        if dry_run {
            ids.insert(&d.id, id.unwrap_or_else(|| format!("dry:{}", d.id)));
            continue;
        }
        let saved = db.save_vnc_desktop(vault, id.as_deref(), input).await?;
        ids.insert(&d.id, saved.id);
    }

    let existing = db.vnc_mosaics().await?;
    for m in s.mosaics.iter().flatten() {
        let label = format!("mosaico {}", m.name);
        let mut desktops: Vec<String> = Vec::new();
        for local in m.desktops.iter().filter_map(|d| ids.get(d.as_str())) {
            if !desktops.contains(local) {
                desktops.push(local.clone());
            }
        }
        let input = VncMosaicInput {
            name: m.name.clone(),
            columns: m.columns,
            quality: m.quality,
            compression: m.compression,
            desktops,
        };
        if input.validate().is_err() {
            report
                .warnings
                .push(kiitos_i18n::t!("portable.invalid", item = label));
            continue;
        }
        let found = existing
            .iter()
            .find(|e| e.name.eq_ignore_ascii_case(&m.name));
        let id = match (found, strategy) {
            (Some(_), ConflictStrategy::Skip) => {
                report.skipped.push(label);
                continue;
            }
            (Some(e), ConflictStrategy::Replace) => {
                report.updated.push(label.clone());
                Some(e.id.clone())
            }
            _ => {
                report.created.push(label.clone());
                None
            }
        };
        if input.desktops.len() < m.desktops.len() {
            report.warnings.push(format!(
                "{label}: algunos escritorios no existen y se omitieron"
            ));
        }
        if !dry_run {
            db.save_vnc_mosaic(id.as_deref(), input).await?;
        }
    }
    Ok(())
}

/// Same matching rule as the desktops.
async fn import_minecraft(
    db: &Db,
    vault: &UnlockedVault,
    s: &Sections,
    strategy: ConflictStrategy,
    dry_run: bool,
    map_host: &(dyn Fn(&str) -> Option<String> + Sync),
    report: &mut ImportReport,
) -> Result<()> {
    let existing = db.minecraft_servers().await?;
    for m in s.minecraft_servers.iter().flatten() {
        let label = kiitos_i18n::t!("portable.minecraft", name = m.name);
        let Ok(host_id) = item_host(m.host.as_deref(), &m.mode, map_host) else {
            report
                .warnings
                .push(kiitos_i18n::t!("portable.host_missing", item = label));
            continue;
        };
        let input = kiitos_core::minecraft::MinecraftServerInput {
            name: m.name.clone(),
            host_id: host_id.clone(),
            mode: m.mode.clone(),
            rcon_host: m.rcon_host.clone(),
            rcon_port: m.rcon_port,
            password: None,
            server_dir: m.server_dir.clone(),
            log_path: m.log_path.clone(),
            log_sudo: m.log_sudo,
        };
        if input.validate().is_err() {
            report
                .warnings
                .push(kiitos_i18n::t!("portable.invalid", item = label));
            continue;
        }
        let found = existing.iter().find(|e| {
            e.name.eq_ignore_ascii_case(&m.name)
                && e.mode == m.mode
                && e.host_id == host_id
                && e.rcon_host.eq_ignore_ascii_case(&m.rcon_host)
                && e.rcon_port == m.rcon_port
        });
        let id = match (found, strategy) {
            (Some(_), ConflictStrategy::Skip) => {
                report.skipped.push(label);
                continue;
            }
            (Some(e), ConflictStrategy::Replace) => {
                report.updated.push(label.clone());
                Some(e.id.clone())
            }
            _ => {
                report.created.push(label.clone());
                None
            }
        };
        if m.had_password && !(id.is_some() && found.is_some_and(|e| e.has_password())) {
            report.needs_secret.push(label);
        }
        if dry_run {
            continue;
        }
        db.save_minecraft_server(vault, id.as_deref(), input)
            .await?;
    }
    Ok(())
}

/// Converts a stored host back into an input (keeping its secret untouched).
pub fn host_to_input(h: kiitos_core::hosts::Host) -> HostInput {
    HostInput {
        group_id: h.group_id,
        name: h.name,
        address: h.address,
        port: h.port,
        username: h.username,
        auth_method: h.auth_method,
        identity_id: h.identity_id,
        key_id: h.key_id,
        password: None,
        clear_password: false,
        jump_host_id: h.jump_host_id,
        agent_forwarding: h.agent_forwarding,
        keepalive_secs: h.keepalive_secs,
        env: h.env,
        startup_command: h.startup_command,
        terminal_profile_id: h.terminal_profile_id,
        color: h.color,
        notes: h.notes,
        favorite: h.favorite,
        os_hint: h.os_hint,
        tags: h.tags,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use kiitos_vault::KdfParams;

    #[tokio::test]
    async fn export_import_roundtrip_without_secrets() {
        let db = Db::memory().await.unwrap();
        let v = db
            .create_vault(b"pw", KdfParams::insecure_for_tests())
            .await
            .unwrap();
        let g = db
            .create_group(GroupInput {
                name: "Prod".into(),
                ..Default::default()
            })
            .await
            .unwrap();
        let sub = db
            .create_group(GroupInput {
                name: "Web".into(),
                parent_id: Some(g.id.clone()),
                ..Default::default()
            })
            .await
            .unwrap();
        let jump = db
            .save_host(
                &v,
                None,
                HostInput {
                    name: "bastion".into(),
                    address: "192.0.2.1".into(),
                    ..Default::default()
                },
            )
            .await
            .unwrap();
        let h = db
            .save_host(
                &v,
                None,
                HostInput {
                    name: "web-01".into(),
                    address: "10.0.1.10".into(),
                    group_id: Some(sub.id.clone()),
                    password: Some("topsecret".into()),
                    jump_host_id: Some(jump.id.clone()),
                    tags: vec!["web".into()],
                    ..Default::default()
                },
            )
            .await
            .unwrap();
        db.save_forward(
            None,
            PortForwardInput {
                host_id: h.id.clone(),
                kind: ForwardKind::Local,
                bind_address: None,
                bind_port: 5433,
                target_host: Some("db".into()),
                target_port: Some(5432),
                auto_start: false,
            },
        )
        .await
        .unwrap();
        let file = export(
            &db,
            &[Section::Groups, Section::Hosts, Section::PortForwards],
            "test",
        )
        .await
        .unwrap();
        let text = serde_json::to_string_pretty(&file).unwrap();
        assert!(!text.contains("topsecret"));
        assert!(text.contains("\"had_password\": true"));

        let db2 = Db::memory().await.unwrap();
        let v2 = db2
            .create_vault(b"pw", KdfParams::insecure_for_tests())
            .await
            .unwrap();
        let parsed = parse(&text).unwrap();
        let preview = import(&db2, &v2, &parsed, ConflictStrategy::Skip, true)
            .await
            .unwrap();
        assert_eq!(preview.created.len(), 5);
        assert!(db2.list_hosts().await.unwrap().is_empty());
        let report = import(&db2, &v2, &parsed, ConflictStrategy::Skip, false)
            .await
            .unwrap();
        assert_eq!(report.needs_secret.len(), 1);
        let hosts = db2.list_hosts().await.unwrap();
        assert_eq!(hosts.len(), 2);
        let web = hosts.iter().find(|h| h.name == "web-01").unwrap();
        assert!(web.jump_host_id.is_some());
        assert!(!web.has_password);
        let groups = db2.list_groups().await.unwrap();
        assert_eq!(groups.len(), 2);
        assert_eq!(db2.list_forwards(None).await.unwrap().len(), 1);

        let again = import(&db2, &v2, &parsed, ConflictStrategy::Skip, false)
            .await
            .unwrap();
        // 2 groups, 2 hosts and the tunnel already present.
        assert_eq!(again.skipped.len(), 5);
        assert_eq!(db2.list_hosts().await.unwrap().len(), 2);
        assert_eq!(db2.list_forwards(None).await.unwrap().len(), 1);
        let replaced = import(&db2, &v2, &parsed, ConflictStrategy::Replace, false)
            .await
            .unwrap();
        assert_eq!(replaced.updated.len(), 5); // 2 groups, 2 hosts and the tunnel
        // A tunnels-only file into the original database updates in place.
        let only = export(&db2, &[Section::PortForwards], "test")
            .await
            .unwrap();
        let r = import(&db2, &v2, &only, ConflictStrategy::Skip, false)
            .await
            .unwrap();
        assert_eq!((r.skipped.len(), r.warnings.len()), (1, 0));
        assert_eq!(db2.list_forwards(None).await.unwrap().len(), 1);
    }

    #[tokio::test]
    async fn monitors_snippets_automations_and_zabbix_roundtrip() {
        use kiitos_core::automations::{AutomationInput, SnippetInput, Step, Targets};
        use kiitos_core::monitors::MonitorInput;
        use kiitos_core::zabbix::ZabbixServerInput;
        let db = Db::memory().await.unwrap();
        let v = db
            .create_vault(b"pw", KdfParams::insecure_for_tests())
            .await
            .unwrap();
        let h = db
            .save_host(
                &v,
                None,
                HostInput {
                    name: "web".into(),
                    address: "10.0.0.5".into(),
                    ..Default::default()
                },
            )
            .await
            .unwrap();
        db.save_monitor(
            &v,
            None,
            MonitorInput {
                name: "nginx".into(),
                host_id: Some(h.id.clone()),
                group_name: None,
                config: serde_json::json!({"kind": "ssh_command", "host_id": h.id, "command": "systemctl is-active nginx", "expected_exit": 0, "expected_output": null}),
                secret: Some("x".into()),
                clear_secret: false,
                interval_secs: 60,
                timeout_secs: 10,
                retries: 1,
                retry_interval_secs: 20,
                enabled: true,
                reminder_minutes: None,
                channel_ids: vec![],
                kind: "ssh_command".into(),
                target: "systemctl is-active nginx".into(),
            },
        )
        .await
        .unwrap();
        db.save_snippet(
            None,
            SnippetInput {
                name: "up".into(),
                script: "uptime".into(),
                shell: "sh".into(),
                variables: vec![],
                tags: vec![],
            },
        )
        .await
        .unwrap();
        db.save_automation(
            None,
            AutomationInput {
                name: "deploy".into(),
                description: String::new(),
                targets: Targets {
                    host_ids: vec![h.id.clone()],
                    group_ids: vec![],
                    tags: vec![],
                },
                variables: vec![],
                steps: vec![Step {
                    kind: "run".into(),
                    config: serde_json::json!({"command": "true"}),
                }],
                schedule: None,
                missed_run_policy: "skip".into(),
                concurrency: 1,
                stop_on_error: true,
                notify: "never".into(),
                enabled: true,
            },
        )
        .await
        .unwrap();
        db.save_zabbix_server(
            &v,
            None,
            ZabbixServerInput {
                name: "Z".into(),
                url: "https://z.example.com".into(),
                token: Some("tok".into()),
                verify_tls: true,
                poll_interval_secs: 30,
                min_severity_notify: 3,
            },
            None,
        )
        .await
        .unwrap();
        let all = [
            Section::Hosts,
            Section::Monitors,
            Section::Snippets,
            Section::Automations,
            Section::ZabbixServers,
        ];
        let file = export(&db, &all, "t").await.unwrap();
        let text = serde_json::to_string(&file).unwrap();
        assert!(!text.contains("tok"));
        let db2 = Db::memory().await.unwrap();
        let v2 = db2
            .create_vault(b"pw", KdfParams::insecure_for_tests())
            .await
            .unwrap();
        let r = import(
            &db2,
            &v2,
            &parse(&text).unwrap(),
            ConflictStrategy::Skip,
            false,
        )
        .await
        .unwrap();
        assert_eq!(r.needs_secret.len(), 2, "{r:?}");
        let new_host = db2.list_hosts().await.unwrap()[0].id.clone();
        let m = &db2.list_monitors().await.unwrap()[0];
        assert_eq!(
            m.config["host_id"],
            serde_json::Value::String(new_host.clone())
        );
        assert_eq!(m.target, "systemctl is-active nginx");
        assert_eq!(
            db2.list_automations().await.unwrap()[0].targets.host_ids,
            vec![new_host]
        );
        assert_eq!(db2.list_snippets().await.unwrap().len(), 1);
        assert_eq!(db2.list_zabbix_servers().await.unwrap().len(), 1);
    }

    #[tokio::test]
    async fn desktops_and_minecraft_roundtrip_without_passwords() {
        use kiitos_core::minecraft::MinecraftServerInput;
        use kiitos_core::vnc::{VncDesktopInput, VncMosaicInput};
        async fn open() -> (Db, UnlockedVault) {
            let db = Db::memory().await.unwrap();
            let v = db
                .create_vault(b"pw", KdfParams::insecure_for_tests())
                .await
                .unwrap();
            (db, v)
        }
        let (db, v) = open().await;
        let host = HostInput {
            name: "pc".into(),
            address: "192.0.2.9".into(),
            ..Default::default()
        };
        let h = db.save_host(&v, None, host).await.unwrap();
        let desktop = |name: &str, host: Option<&str>| VncDesktopInput {
            name: name.into(),
            host_id: host.map(Into::into),
            mode: if host.is_some() { "ssh" } else { "direct" }.into(),
            vnc_host: "127.0.0.1".into(),
            vnc_port: 5900,
            password: Some("vncpw".into()),
            quality: 6,
            compression: 2,
        };
        let a = desktop("A", Some(&h.id));
        let a = db.save_vnc_desktop(&v, None, a).await.unwrap();
        let b = db
            .save_vnc_desktop(&v, None, desktop("B", None))
            .await
            .unwrap();
        let mosaic = VncMosaicInput {
            name: "Sala".into(),
            columns: 2,
            quality: 2,
            compression: 9,
            desktops: vec![b.id, a.id],
        };
        db.save_vnc_mosaic(None, mosaic).await.unwrap();
        let server = MinecraftServerInput {
            name: "Survival".into(),
            host_id: Some(h.id.clone()),
            mode: "ssh".into(),
            rcon_host: "127.0.0.1".into(),
            rcon_port: 25575,
            password: Some("rconpw".into()),
            server_dir: "/srv/mc".into(),
            log_path: String::new(),
            log_sudo: true,
        };
        db.save_minecraft_server(&v, None, server).await.unwrap();

        // Only what was chosen is in the file, and never a password.
        let only = export(&db, &[Section::Desktops], "t").await.unwrap();
        assert!(only.sections.hosts.is_none() && only.sections.minecraft_servers.is_none());
        let all = [Section::Hosts, Section::Desktops, Section::MinecraftServers];
        let text = serde_json::to_string(&export(&db, &all, "t").await.unwrap()).unwrap();
        assert!(!text.contains("vncpw") && !text.contains("rconpw"));
        let file = parse(&text).unwrap();

        // Without its host, an SSH desktop is reported instead of imported.
        let (db3, v3) = open().await;
        let r = import(&db3, &v3, &only, ConflictStrategy::Skip, false)
            .await
            .unwrap();
        assert_eq!((r.created.len(), r.warnings.len()), (2, 2), "{r:?}");
        assert_eq!(db3.vnc_mosaics().await.unwrap()[0].desktops.len(), 1);

        let (db2, v2) = open().await;
        let preview = import(&db2, &v2, &file, ConflictStrategy::Skip, true)
            .await
            .unwrap();
        assert!(db2.vnc_desktops().await.unwrap().is_empty());
        let r = import(&db2, &v2, &file, ConflictStrategy::Skip, false)
            .await
            .unwrap();
        assert_eq!(r.created, preview.created);
        assert_eq!((r.created.len(), r.needs_secret.len()), (5, 3), "{r:?}");
        assert!(r.warnings.is_empty(), "{r:?}");
        let new_host = db2.list_hosts().await.unwrap()[0].id.clone();
        let desktops = db2.vnc_desktops().await.unwrap();
        assert_eq!(desktops[0].host_id.as_ref(), Some(&new_host));
        assert_eq!(
            db2.vnc_mosaics().await.unwrap()[0].desktops,
            [desktops[1].id.clone(), desktops[0].id.clone()]
        );
        let mc = &db2.minecraft_servers().await.unwrap()[0];
        assert_eq!(mc.host_id.as_ref(), Some(&new_host));
        assert!(mc.log_sudo && !mc.has_password());
        let again = import(&db2, &v2, &file, ConflictStrategy::Skip, false)
            .await
            .unwrap();
        assert_eq!(again.skipped.len(), 5, "{again:?}");
        assert!(again.created.is_empty());

        // Invalid entries are reported the same in the preview and the import,
        // and the rest is still imported.
        let mut broken = file.clone();
        broken.sections.desktops.as_mut().unwrap()[1].vnc_port = 0;
        broken.sections.mosaics.as_mut().unwrap()[0].columns = 99;
        broken.sections.minecraft_servers.as_mut().unwrap()[0].server_dir = "srv".into();
        let (db4, v4) = open().await;
        let preview = import(&db4, &v4, &broken, ConflictStrategy::Skip, true)
            .await
            .unwrap();
        assert!(db4.list_hosts().await.unwrap().is_empty());
        let done = import(&db4, &v4, &broken, ConflictStrategy::Skip, false)
            .await
            .unwrap();
        assert_eq!(preview.warnings.len(), 3, "{preview:?}");
        assert_eq!(
            (&preview.created, &preview.warnings),
            (&done.created, &done.warnings)
        );
        assert_eq!(done.created.len(), 2, "{done:?}"); // host and desktop A
        assert_eq!(db4.vnc_desktops().await.unwrap().len(), 1);

        // Same name, other address: a new entry, the stored one is untouched.
        let mut moved = file.clone();
        moved.sections.minecraft_servers.as_mut().unwrap()[0].rcon_host = "203.0.113.7".into();
        moved.sections.desktops.as_mut().unwrap()[1].vnc_host = "203.0.113.7".into();
        import(&db, &v, &moved, ConflictStrategy::Replace, false)
            .await
            .unwrap();
        let servers = db.minecraft_servers().await.unwrap();
        assert_eq!(servers.len(), 2);
        assert!(
            servers
                .iter()
                .all(|m| m.has_password() == (m.rcon_host == "127.0.0.1"))
        );
        let desktops = db.vnc_desktops().await.unwrap();
        assert_eq!(desktops.len(), 3);
        assert!(
            desktops
                .iter()
                .all(|d| d.has_password() == (d.vnc_host == "127.0.0.1"))
        );
    }

    #[test]
    fn rejects_foreign_files() {
        assert!(
            parse(
                r#"{"format":"other","schema":1,"exported_at":"","app_version":"","sections":{}}"#
            )
            .is_err()
        );
        assert!(parse(r#"{"format":"kiitos-export","schema":99,"exported_at":"","app_version":"","sections":{}}"#).is_err());
    }
}
