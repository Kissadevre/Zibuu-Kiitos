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
    /// Sections owned by later modules, kept as raw JSON here.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub monitors: Option<serde_json::Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub snippets: Option<serde_json::Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub automations: Option<serde_json::Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub zabbix_servers: Option<serde_json::Value>,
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
                    report.warnings.push(format!(
                        "{who}: falta la llave «{}» ({})",
                        k.name, k.fingerprint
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
                    report.skipped.push(format!("identidad {}", i.name));
                    identity_map.insert(i.id.clone(), e.id.clone());
                }
                (Some(e), ConflictStrategy::Replace) => {
                    report.updated.push(format!("identidad {}", i.name));
                    if !dry_run {
                        db.save_identity(vault, Some(&e.id), input).await?;
                    }
                    identity_map.insert(i.id.clone(), e.id.clone());
                }
                (found, _) => {
                    if found.is_some() {
                        report.conflicts.push(format!("identidad {}", i.name));
                    }
                    report.created.push(format!("identidad {}", i.name));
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
                report.skipped.push(format!("grupo {path}"));
                group_map.insert(g.id.clone(), e.id.clone());
                continue;
            }
            report.created.push(format!("grupo {path}"));
            if dry_run {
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
                    host_map.insert(h.id.clone(), format!("dry:{}", h.id));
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
                        .push(format!("jump host ignorado para {host_id}"));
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
                report
                    .warnings
                    .push(format!("túnel {}:{} sin host", f.bind_address, f.bind_port));
                continue;
            };
            let label = format!("túnel {}:{}", f.bind_address, f.bind_port);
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
    Ok(report)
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
        assert_eq!(replaced.updated.len(), 3);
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
