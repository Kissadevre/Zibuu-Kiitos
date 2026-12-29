//! Docker panel over SSH (docs/modulos/docker.md): containers and Compose
//! projects, stats, start/stop/restart, `pull` + `up -d`, shell and logs.
//! Never `down -v`, `prune` or deleting volumes, images or networks.

use std::sync::Arc;

use serde::{Deserialize, Serialize};
use tauri::State;
use tauri::ipc::Channel;
use ts_rs::TS;

use crate::commands::server::{StreamAudit, record, safe_name, start_stream_on};
use crate::error::{AppError, AppResult};
use crate::remote::{self, sh_quote};
use crate::state::AppState;

type S<'a> = State<'a, Arc<AppState>>;

/// One line of JSON per container (labels read one by one: the
/// `config_files` label holds commas).
const PS_FORMAT: &str = r#"{"id":{{json .ID}},"name":{{json .Names}},"image":{{json .Image}},"state":{{json .State}},"status":{{json .Status}},"ports":{{json .Ports}},"created":{{json .CreatedAt}},"project":{{json (.Label "com.docker.compose.project")}},"service":{{json (.Label "com.docker.compose.service")}},"dir":{{json (.Label "com.docker.compose.project.working_dir")}},"files":{{json (.Label "com.docker.compose.project.config_files")}}}"#;

#[derive(Debug, Clone, Serialize, TS)]
#[ts(export)]
pub struct DockerContainer {
    pub id: String,
    pub name: String,
    pub image: String,
    /// `running`, `exited`, `paused`, `restarting`, `created`, `dead`.
    pub state: String,
    /// Human status, e.g. `Up 3 hours (healthy)`.
    pub status: String,
    pub ports: String,
    pub created: String,
    pub compose_project: Option<String>,
    pub compose_service: Option<String>,
    pub compose_dir: Option<String>,
    pub compose_files: Vec<String>,
}

#[derive(Debug, Clone, Serialize, TS)]
#[ts(export)]
pub struct DockerOverview {
    /// `docker` exists on the host.
    pub available: bool,
    /// The SSH user cannot reach the Docker daemon without sudo.
    pub needs_sudo: bool,
    pub containers: Vec<DockerContainer>,
}

#[derive(Debug, Clone, Serialize, TS)]
#[ts(export)]
pub struct DockerStats {
    pub id: String,
    pub name: String,
    pub cpu_percent: f64,
    pub mem_percent: f64,
    /// e.g. `120.5MiB / 1.94GiB`
    pub mem_usage: String,
    pub net_io: String,
    pub block_io: String,
}

#[derive(Debug, Clone, Copy, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum DockerAction {
    Start,
    Stop,
    Restart,
}

impl DockerAction {
    fn verb(self) -> &'static str {
        match self {
            DockerAction::Start => "start",
            DockerAction::Stop => "stop",
            DockerAction::Restart => "restart",
        }
    }
}

#[derive(Deserialize)]
struct PsLine {
    id: String,
    name: String,
    image: String,
    state: String,
    status: String,
    ports: String,
    created: String,
    project: String,
    service: String,
    dir: String,
    files: String,
}

fn non_empty(s: String) -> Option<String> {
    (!s.is_empty()).then_some(s)
}

/// Parses `docker ps --format PS_FORMAT` output.
fn parse_ps(out: &str) -> Vec<DockerContainer> {
    out.lines()
        .filter_map(|l| serde_json::from_str::<PsLine>(l.trim()).ok())
        .map(|p| DockerContainer {
            id: p.id,
            name: p.name,
            image: p.image,
            state: p.state,
            status: p.status,
            ports: p.ports,
            created: p.created,
            compose_files: p
                .files
                .split(',')
                .map(str::trim)
                .filter(|f| !f.is_empty())
                .map(str::to_string)
                .collect(),
            compose_project: non_empty(p.project),
            compose_service: non_empty(p.service),
            compose_dir: non_empty(p.dir),
        })
        .collect()
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct StatsLine {
    #[serde(rename = "ID")]
    id: String,
    name: String,
    #[serde(rename = "CPUPerc")]
    cpu_perc: String,
    mem_perc: String,
    mem_usage: String,
    #[serde(rename = "NetIO")]
    net_io: String,
    #[serde(rename = "BlockIO")]
    block_io: String,
}

fn percent(s: &str) -> f64 {
    s.trim().trim_end_matches('%').parse().unwrap_or(0.0)
}

fn parse_stats(out: &str) -> Vec<DockerStats> {
    out.lines()
        .filter_map(|l| serde_json::from_str::<StatsLine>(l.trim()).ok())
        .map(|s| DockerStats {
            id: s.id,
            name: s.name,
            cpu_percent: percent(&s.cpu_perc),
            mem_percent: percent(&s.mem_perc),
            mem_usage: s.mem_usage,
            net_io: s.net_io,
            block_io: s.block_io,
        })
        .collect()
}

fn denied(stderr: &str) -> bool {
    let s = stderr.to_lowercase();
    s.contains("permission denied") && (s.contains("docker.sock") || s.contains("docker daemon"))
}

fn missing(stderr: &str) -> bool {
    let s = stderr.to_lowercase();
    s.contains("docker: command not found") || s.contains("docker: not found")
}

/// Runs a docker command; maps "no Docker" and "no access" to error codes.
async fn docker(
    st: &Arc<AppState>,
    host_id: &str,
    command: &str,
    sudo: bool,
) -> AppResult<kiitos_ssh::ExecOutput> {
    docker_on(st, host_id, None, command, sudo).await
}

/// Like [`docker`], optionally on a pinned connection.
async fn docker_on(
    st: &Arc<AppState>,
    host_id: &str,
    pinned: Option<&Arc<kiitos_ssh::SshConnection>>,
    command: &str,
    sudo: bool,
) -> AppResult<kiitos_ssh::ExecOutput> {
    let out = match pinned {
        Some(conn) => {
            remote::run_on(st, host_id, conn, command, sudo, None, 4 * 1024 * 1024).await?
        }
        None => remote::run(st, host_id, command, sudo, None).await?,
    };
    if out.exit_code != Some(0) {
        if missing(&out.stderr) {
            return Err(AppError::coded("docker_missing", "docker is not installed"));
        }
        if denied(&out.stderr) {
            return Err(AppError::coded(
                "docker_denied",
                out.stderr.trim().to_string(),
            ));
        }
        return Err(AppError::coded(
            "docker_command",
            out.stderr.trim().to_string(),
        ));
    }
    Ok(out)
}

/// Containers (all, also stopped) grouped later by Compose project.
#[tauri::command]
pub async fn docker_overview(
    state: S<'_>,
    host_id: String,
    sudo: bool,
) -> AppResult<DockerOverview> {
    state.vault().await?;
    let st = state.inner().clone();
    let cmd = format!("docker ps -a --no-trunc --format {}", sh_quote(PS_FORMAT));
    match docker(&st, &host_id, &cmd, sudo).await {
        Ok(out) => Ok(DockerOverview {
            available: true,
            needs_sudo: false,
            containers: parse_ps(&out.stdout),
        }),
        Err(AppError::Coded("docker_missing", _)) => Ok(DockerOverview {
            available: false,
            needs_sudo: false,
            containers: Vec::new(),
        }),
        Err(AppError::Coded("docker_denied", _)) if !sudo => Ok(DockerOverview {
            available: true,
            needs_sudo: true,
            containers: Vec::new(),
        }),
        Err(e) => Err(e),
    }
}

/// CPU and memory of the running containers (one sample).
#[tauri::command]
pub async fn docker_stats(
    state: S<'_>,
    host_id: String,
    sudo: bool,
) -> AppResult<Vec<DockerStats>> {
    state.vault().await?;
    let st = state.inner().clone();
    let out = docker(
        &st,
        &host_id,
        "docker stats --no-stream --format '{{json .}}'",
        sudo,
    )
    .await?;
    Ok(parse_stats(&out.stdout))
}

/// Start, stop or restart one container.
#[tauri::command]
pub async fn docker_container_action(
    state: S<'_>,
    host_id: String,
    container: String,
    action: DockerAction,
    sudo: bool,
) -> AppResult<()> {
    state.vault().await?;
    let st = state.inner().clone();
    let name = safe_name(&container)?;
    let cmd = format!("docker {} {}", action.verb(), sh_quote(name));
    let result = docker(&st, &host_id, &cmd, sudo).await.map(|_| ());
    let outcome = result.as_ref().map(|_| ()).map_err(ToString::to_string);
    record(&st, &host_id, "docker", action.verb(), name, &outcome).await;
    result
}

/// Where a Compose project lives, from its containers' labels.
#[derive(Debug, PartialEq)]
struct Location {
    dir: String,
    files: Vec<String>,
    /// `--env-file` given when it was deployed (label set by Compose 2.20+).
    env_files: Vec<String>,
    /// Services that have containers (profiled ones included).
    services: Vec<String>,
}

fn split_list(s: &str) -> Vec<String> {
    s.split(',')
        .map(str::trim)
        .filter(|x| !x.is_empty())
        .map(str::to_string)
        .collect()
}

#[derive(Deserialize)]
struct LabelLine {
    dir: String,
    files: String,
    #[serde(default)]
    env: String,
    #[serde(default)]
    service: String,
}

/// Parses one JSON object per container of the project (see [`locate`]).
/// `Err` when its containers disagree on folder, files or env files (a
/// partial deployment with other overrides): no single configuration fits.
fn compose_location(out: &str) -> Result<Option<Location>, ()> {
    let mut found: Option<Location> = None;
    for l in out.lines() {
        let Ok(line) = serde_json::from_str::<LabelLine>(l.trim()) else {
            continue;
        };
        let files = split_list(&line.files);
        if line.dir.is_empty() || files.is_empty() {
            continue;
        }
        let env_files = split_list(&line.env);
        match &mut found {
            None => {
                found = Some(Location {
                    dir: line.dir,
                    files,
                    env_files,
                    services: Vec::new(),
                });
            }
            Some(loc)
                if loc.dir != line.dir || loc.files != files || loc.env_files != env_files =>
            {
                return Err(());
            }
            Some(_) => {}
        }
        if let Some(loc) = &mut found
            && safe_name(&line.service).is_ok()
            && !loc.services.contains(&line.service)
        {
            loc.services.push(line.service);
        }
    }
    Ok(found)
}

/// The project's deployment metadata. `Ok(None)`: no labels (not started by
/// Compose files); an error reading them is returned, never guessed around.
async fn locate(
    st: &Arc<AppState>,
    host_id: &str,
    pinned: Option<&Arc<kiitos_ssh::SshConnection>>,
    project: &str,
    sudo: bool,
) -> AppResult<Option<Location>> {
    let cmd = format!(
        "docker ps -a --filter {} --format {}",
        sh_quote(&format!("label=com.docker.compose.project={project}")),
        sh_quote(
            r#"{"dir":{{json (.Label "com.docker.compose.project.working_dir")}},"files":{{json (.Label "com.docker.compose.project.config_files")}},"env":{{json (.Label "com.docker.compose.project.environment_file")}},"service":{{json (.Label "com.docker.compose.service")}}}"#
        )
    );
    let out = docker_on(st, host_id, pinned, &cmd, sudo).await?;
    compose_location(&out.stdout).map_err(|()| {
        AppError::coded(
            "docker_command",
            "the project's containers were deployed with different configurations",
        )
    })
}

/// `--project-directory`, `-f` and `--env-file` options for a located
/// project: paths resolve as they did when it was deployed.
fn compose_options(dir: &str, files: &[String], env_files: &[String]) -> String {
    let mut o = format!(" --project-directory {}", sh_quote(dir));
    o.extend(files.iter().map(|f| format!(" -f {}", sh_quote(f))));
    for e in env_files {
        o.push_str(&format!(" --env-file {}", sh_quote(e)));
    }
    o
}

/// Compose project names: lowercase letters, digits, `-` and `_`.
fn project_name(s: &str) -> AppResult<&str> {
    let ok = !s.is_empty()
        && s.len() <= 128
        && s.chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_')
        && !s.starts_with('-');
    if ok {
        Ok(s)
    } else {
        Err(AppError::coded("invalid", "invalid project name"))
    }
}

/// Start, stop or restart every container of a Compose project (found by
/// its label; no compose file needed).
#[tauri::command]
pub async fn docker_project_action(
    state: S<'_>,
    host_id: String,
    project: String,
    action: DockerAction,
    sudo: bool,
) -> AppResult<()> {
    state.vault().await?;
    let st = state.inner().clone();
    let p = project_name(&project)?;
    // Every container of the project, by its label: no Compose files are
    // needed (they may have moved) and profiled services are included.
    let cmd = format!(
        "ids=$(docker ps -aq --filter {}); [ -n \"$ids\" ] || {{ echo 'no containers for this project' >&2; exit 1; }}; docker {} $ids",
        sh_quote(&format!("label=com.docker.compose.project={p}")),
        action.verb()
    );
    let result = docker(&st, &host_id, &cmd, sudo).await.map(|_| ());
    let outcome = result.as_ref().map(|_| ()).map_err(ToString::to_string);
    record(
        &st,
        &host_id,
        "docker",
        &format!("compose_{}", action.verb()),
        p,
        &outcome,
    )
    .await;
    result
}

/// `docker compose pull` then `up -d` in the project's folder, with its
/// compose files; output streams like a log (end: `logs://end`).
#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub async fn docker_compose_update(
    state: S<'_>,
    host_id: String,
    project: String,
    working_dir: String,
    config_files: Vec<String>,
    sudo: bool,
    on_output: Channel,
) -> AppResult<String> {
    state.vault().await?;
    let p = project_name(&project)?.to_string();
    let st = state.inner().clone();
    // One connection for checking and running: the update runs on the
    // server its preparation looked at.
    let pinned = crate::connect::connection(&st, &host_id).await?;
    // A failed preparation is an attempted change too: it goes to the log.
    let cmd = match compose_update_command(
        &st,
        &host_id,
        &pinned,
        &p,
        &working_dir,
        &config_files,
        sudo,
    )
    .await
    {
        Ok(cmd) => cmd,
        Err(e) => {
            record(
                &st,
                &host_id,
                "docker",
                "compose_update",
                &p,
                &Err(e.to_string()),
            )
            .await;
            return Err(e);
        }
    };
    start_stream_on(
        &st,
        host_id,
        Some(pinned),
        cmd,
        sudo,
        on_output,
        Some(StreamAudit {
            module: "docker",
            action: "compose_update",
            target: p,
        }),
    )
    .await
}

/// Builds the update command from the project's current deployment: its
/// folder, files and env files (image tags, paths…), and exactly the
/// deployed services the files still define (profiled ones too). Anything
/// missing or different from what the user confirmed stops it here.
async fn compose_update_command(
    st: &Arc<AppState>,
    host_id: &str,
    pinned: &Arc<kiitos_ssh::SshConnection>,
    p: &str,
    working_dir: &str,
    config_files: &[String],
    sudo: bool,
) -> AppResult<String> {
    let loc = locate(st, host_id, Some(pinned), p, sudo)
        .await?
        .ok_or_else(|| {
            AppError::coded(
                "docker_command",
                "the project's deployment details are gone; refresh and try again",
            )
        })?;
    if loc.dir != working_dir || loc.files != config_files {
        return Err(AppError::coded(
            "docker_command",
            "the project changed since it was shown; refresh and try again",
        ));
    }
    let base = format!(
        "docker compose -p {}{}",
        sh_quote(p),
        compose_options(&loc.dir, &loc.files, &loc.env_files)
    );
    let wd = sh_quote(&loc.dir);
    // Only services the files still define (an orphan container of a
    // removed service would make Compose reject the whole command).
    let defined_cmd = format!(
        "cd -- {wd} && {{ {base} --profile '*' config --services 2>/dev/null || {base} config --services; }}"
    );
    let defined = docker_on(st, host_id, Some(pinned), &defined_cmd, sudo).await?;
    let defined: Vec<&str> = defined.stdout.lines().map(str::trim).collect();
    let deployed = !loc.services.is_empty();
    let services: Vec<&String> = loc
        .services
        .iter()
        .filter(|svc| defined.contains(&svc.as_str()))
        .collect();
    // Never widen to "every service" when the deployed ones are all gone.
    if deployed && services.is_empty() {
        return Err(AppError::coded(
            "docker_command",
            "none of the deployed services is in the compose files any more",
        ));
    }
    let named: String = services
        .iter()
        .map(|svc| format!(" {}", sh_quote(svc)))
        .collect();
    Ok(if named.is_empty() {
        format!("cd -- {wd} && {base} pull 2>&1 && {base} up -d 2>&1")
    } else {
        format!("cd -- {wd} && {base} pull{named} 2>&1 && {base} up -d --no-deps{named} 2>&1")
    })
}

/// Command for a shell inside a container (bash if present, else sh).
fn exec_command(container: &str, sudo_prefix: &str) -> String {
    format!(
        "{sudo_prefix}docker exec -it -e TERM=xterm-256color {} sh -c 'command -v bash >/dev/null 2>&1 && exec bash || exec sh'",
        sh_quote(container)
    )
}

/// Opens a terminal with a shell inside a container. With sudo it needs a
/// NOPASSWD rule: a password cannot be typed safely into an interactive
/// terminal (`docker_shell_needs_access`).
#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub async fn terminal_open_docker(
    state: S<'_>,
    app: tauri::AppHandle,
    host_id: String,
    container: String,
    sudo: bool,
    cols: u32,
    rows: u32,
    on_output: Channel,
) -> AppResult<crate::commands::terminal::OpenedTerminal> {
    state.vault().await?;
    let st = state.inner().clone();
    let name = safe_name(&container)?.to_string();
    let prefix = if sudo {
        // What the terminal runs is `sudo docker …`: probe exactly that (a
        // NOPASSWD rule may cover docker but not a shell).
        let conn = crate::connect::connection(&st, &host_id).await?;
        let probe = conn
            .exec("LC_ALL=C sudo -k -n -- docker version --format x", 4096)
            .await?;
        if probe.exit_code != Some(0) {
            return Err(AppError::coded(
                "docker_shell_needs_access",
                "a container shell needs docker access without a sudo password",
            ));
        }
        "LC_ALL=C sudo -n -- "
    } else {
        ""
    };
    crate::commands::terminal::open_command_terminal(
        &st,
        app,
        &host_id,
        &exec_command(&name, prefix),
        &format!("{name} (contenedor)"),
        cols,
        rows,
        on_output,
    )
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_ps_lines_with_compose_labels() {
        let out = r#"{"id":"abc","name":"web-1","image":"nginx:alpine","state":"running","status":"Up 2 hours","ports":"0.0.0.0:80->80/tcp","created":"2026-12-03","project":"shop","service":"web","dir":"/srv/shop","files":"/srv/shop/compose.yaml,/srv/shop/compose.prod.yaml"}
{"id":"def","name":"lonely","image":"redis","state":"exited","status":"Exited (0)","ports":"","created":"2026-12-01","project":"","service":"","dir":"","files":""}
not json"#;
        let c = parse_ps(out);
        assert_eq!(c.len(), 2);
        assert_eq!(c[0].compose_project.as_deref(), Some("shop"));
        assert_eq!(
            c[0].compose_files,
            ["/srv/shop/compose.yaml", "/srv/shop/compose.prod.yaml"]
        );
        assert!(c[1].compose_project.is_none() && c[1].compose_files.is_empty());
    }

    #[test]
    fn parses_stats_and_validates_names() {
        let out = r#"{"BlockIO":"105MB / 60.2MB","CPUPerc":"1.25%","Container":"b59","ID":"b59","MemPerc":"0.04%","MemUsage":"9.406MiB / 22.43GiB","Name":"db","NetIO":"3.83MB / 126B","PIDs":"9"}"#;
        let s = parse_stats(out);
        assert_eq!(s[0].cpu_percent, 1.25);
        assert_eq!(s[0].mem_usage, "9.406MiB / 22.43GiB");
        assert!(project_name("shop_2").is_ok());
        let line = |svc: &str| {
            format!(
                "{{\"dir\":\"/srv/shop|prod\",\"files\":\"/srv/shop|prod/compose.yaml,/srv/shop|prod/prod.yaml\",\"env\":\"/srv/shop|prod/prod.env\",\"service\":\"{svc}\"}}\n"
            )
        };
        let out = format!("{}{}{}", line("web"), line("worker"), line("web"));
        assert_eq!(
            compose_location(&out),
            Ok(Some(Location {
                dir: "/srv/shop|prod".into(),
                files: vec![
                    "/srv/shop|prod/compose.yaml".into(),
                    "/srv/shop|prod/prod.yaml".into()
                ],
                env_files: vec!["/srv/shop|prod/prod.env".into()],
                services: vec!["web".into(), "worker".into()],
            }))
        );
        // Containers deployed with different overrides: refused.
        let other = "{\"dir\":\"/srv/shop|prod\",\"files\":\"/srv/shop|prod/compose.yaml\",\"env\":\"\",\"service\":\"db\"}";
        assert_eq!(
            compose_location(&format!("{}{other}", line("web"))),
            Err(())
        );
        assert_eq!(compose_location("{\"dir\":\"\",\"files\":\"\"}"), Ok(None));
        assert_eq!(
            compose_options("/a b", &["/a b/c.yaml".into()], &["/a/.env".into()]),
            " --project-directory '/a b' -f '/a b/c.yaml' --env-file '/a/.env'"
        );
        assert!(project_name("Shop; rm").is_err());
        assert!(project_name("-x").is_err());
        assert!(exec_command("web-1", "").starts_with("docker exec -it"));
        assert!(denied(
            "permission denied while trying to connect to the Docker daemon socket at unix:///var/run/docker.sock"
        ));
        assert!(missing("bash: line 1: docker: command not found"));
    }
}
