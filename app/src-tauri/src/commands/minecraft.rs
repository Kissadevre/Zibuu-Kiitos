//! Minecraft console over RCON (docs/modulos/minecraft.md): through an SSH tunnel
//! to the host (`direct-tcpip`, RCON never exposed) or a direct connection.
//! `latest.log` follows through `logs.start` with a file source.

use std::sync::Arc;
use std::time::Duration;

use kiitos_core::audit::AuditInput;
use kiitos_core::minecraft::{MinecraftServer, MinecraftServerInput};
use kiitos_rcon::{Rcon, RconError, strip_colors};
use serde::Serialize;
use tauri::State;
use tokio::io::{AsyncRead, AsyncWrite};
use ts_rs::TS;

use crate::error::{AppError, AppResult};
use crate::state::AppState;

type S<'a> = State<'a, Arc<AppState>>;

const TIMEOUT: Duration = Duration::from_secs(10);

trait Stream: AsyncRead + AsyncWrite + Unpin + Send {}
impl<T: AsyncRead + AsyncWrite + Unpin + Send> Stream for T {}

fn rcon_err(e: RconError) -> AppError {
    AppError::coded(e.code(), e.to_string())
}

/// What the interface shows of a server (never the password).
#[derive(Debug, Clone, Serialize, TS)]
#[ts(export)]
pub struct MinecraftServerView {
    #[serde(flatten)]
    #[ts(flatten)]
    pub server: MinecraftServer,
    pub has_password: bool,
    /// The log file the console follows (`None` without folder or path).
    pub log_file: Option<String>,
}

impl From<MinecraftServer> for MinecraftServerView {
    fn from(server: MinecraftServer) -> Self {
        Self {
            has_password: server.has_password(),
            log_file: server.log_file(),
            server,
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, TS)]
#[ts(export)]
pub struct MinecraftStatus {
    pub online: Option<u32>,
    pub max: Option<u32>,
    pub players: Vec<String>,
    /// Paper `tps`: last 1, 5 and 15 minutes.
    pub tps: Vec<f64>,
    /// Paper `mspt`, as text.
    pub mspt: Option<String>,
}

/// Opens an authenticated RCON session to the server.
async fn open(st: &Arc<AppState>, server: &MinecraftServer) -> AppResult<Rcon<Box<dyn Stream>>> {
    let vault = st.vault().await?;
    let sid = server
        .password_secret_id
        .as_deref()
        .ok_or_else(|| AppError::coded("rcon_password_required", "set the RCON password"))?;
    let password = st.db.get_secret(&vault, sid).await?;
    // Borrowed from the zeroizing buffer: no plain copy of the password.
    let password = std::str::from_utf8(&password)
        .map_err(|_| AppError::coded("invalid", "the RCON password is not valid UTF-8"))?;
    let port =
        u16::try_from(server.rcon_port).map_err(|_| AppError::coded("invalid", "invalid port"))?;
    let stream: Box<dyn Stream> = if server.mode == "direct" {
        let tcp = tokio::time::timeout(
            TIMEOUT,
            tokio::net::TcpStream::connect((server.rcon_host.as_str(), port)),
        )
        .await
        .map_err(|_| AppError::coded("rcon_timeout", "no answer from the RCON port"))?
        .map_err(|e| AppError::coded("rcon_io", e.to_string()))?;
        Box::new(tcp)
    } else {
        let host = server
            .host_id
            .as_deref()
            .ok_or_else(|| AppError::coded("invalid", "an SSH tunnel needs a host"))?;
        let conn = crate::connect::connection(st, host).await?;
        let channel = tokio::time::timeout(TIMEOUT, conn.open_tcpip(&server.rcon_host, port))
            .await
            .map_err(|_| AppError::coded("rcon_timeout", "no answer from the RCON port"))?
            .map_err(|e| AppError::coded("rcon_io", e.to_string()))?;
        Box::new(channel.into_stream())
    };
    Rcon::login(stream, password, TIMEOUT)
        .await
        .map_err(rcon_err)
}

async fn run(
    st: &Arc<AppState>,
    server: &MinecraftServer,
    commands: &[&str],
) -> AppResult<Vec<String>> {
    let mut rcon = open(st, server).await?;
    let mut out = Vec::with_capacity(commands.len());
    for c in commands {
        out.push(rcon.command(c).await.map_err(rcon_err)?);
    }
    Ok(out)
}

#[tauri::command]
pub async fn mc_list(state: S<'_>) -> AppResult<Vec<MinecraftServerView>> {
    state.vault().await?;
    Ok(state
        .db
        .minecraft_servers()
        .await?
        .into_iter()
        .map(Into::into)
        .collect())
}

#[tauri::command]
pub async fn mc_save(
    state: S<'_>,
    id: Option<String>,
    input: MinecraftServerInput,
) -> AppResult<MinecraftServerView> {
    let vault = state.vault().await?;
    Ok(state
        .db
        .save_minecraft_server(&vault, id.as_deref(), input)
        .await?
        .into())
}

#[tauri::command]
pub async fn mc_delete(state: S<'_>, id: String) -> AppResult<()> {
    state.vault().await?;
    Ok(state.db.delete_minecraft_server(&id).await?)
}

/// Sends a console command. It is recorded (its first word only: arguments
/// may carry credentials) and kept in the history unless it looks secret.
#[tauri::command]
pub async fn mc_command(state: S<'_>, server_id: String, command: String) -> AppResult<String> {
    state.vault().await?;
    let st = state.inner().clone();
    let server = st.db.minecraft_server(&server_id).await?;
    let command = command.trim().trim_start_matches('/').to_string();
    if command.is_empty() {
        return Err(AppError::coded("invalid", "empty command"));
    }
    // Checked before anything is stored or sent. A NUL would end the RCON
    // body early: the server would run only a prefix of what is shown.
    if command.contains('\0') {
        return Err(AppError::coded("invalid", "command contains a NUL byte"));
    }
    // Checked before anything is stored or sent.
    if command.len() > kiitos_rcon::MAX_COMMAND {
        return Err(AppError::coded(
            "rcon_too_long",
            format!("max {} bytes", kiitos_rcon::MAX_COMMAND),
        ));
    }
    st.db.minecraft_history_add(&server_id, &command).await?;
    let result = run(&st, &server, &[&command])
        .await
        .map(|mut v| v.remove(0));
    let verb = command.split_whitespace().next().unwrap_or_default();
    let detail = result
        .as_ref()
        .err()
        .map(ToString::to_string)
        .unwrap_or_default();
    if let Err(e) = st
        .db
        .audit(AuditInput {
            host_id: server.host_id.as_deref(),
            module: "minecraft",
            action: verb,
            target: &server.name,
            ok: result.is_ok(),
            detail: &detail,
        })
        .await
    {
        tracing::warn!("could not record the command in the log: {e}");
    }
    result
}

/// "There are 2 of a max of 20 players online: a, b" (vanilla and Paper).
fn parse_list(text: &str) -> (Option<u32>, Option<u32>, Vec<String>) {
    let t = strip_colors(text);
    let nums: Vec<u32> = t
        .split(|c: char| !c.is_ascii_digit())
        .filter_map(|n| n.parse().ok())
        .take(2)
        .collect();
    let players = t
        .split_once(':')
        .map(|(_, rest)| {
            rest.split(',')
                .map(str::trim)
                .filter(|p| !p.is_empty())
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default();
    (nums.first().copied(), nums.get(1).copied(), players)
}

/// "TPS from last 1m, 5m, 15m: 20.0, 19.98, *20.0" (Paper).
fn parse_tps(text: &str) -> Vec<f64> {
    let t = strip_colors(text);
    t.rsplit_once(':')
        .map(|(_, rest)| {
            rest.split(',')
                .filter_map(|v| v.trim().trim_start_matches('*').parse().ok())
                .collect()
        })
        .unwrap_or_default()
}

/// Players and performance, for the console's side panel (not recorded:
/// it is an automatic read).
#[tauri::command]
pub async fn mc_status(state: S<'_>, server_id: String) -> AppResult<MinecraftStatus> {
    state.vault().await?;
    let st = state.inner().clone();
    let server = st.db.minecraft_server(&server_id).await?;
    let out = run(&st, &server, &["list", "tps", "mspt"]).await?;
    let (online, max, players) = parse_list(&out[0]);
    let tps = parse_tps(&out[1]);
    let mspt = strip_colors(&out[2]);
    Ok(MinecraftStatus {
        online,
        max,
        players,
        tps,
        // Vanilla answers "Unknown command" to Paper's mspt.
        mspt: (!mspt.trim().is_empty() && !mspt.to_lowercase().contains("unknown"))
            .then(|| mspt.trim().to_string()),
    })
}

#[tauri::command]
pub async fn mc_history(state: S<'_>, server_id: String) -> AppResult<Vec<String>> {
    state.vault().await?;
    Ok(state.db.minecraft_history(&server_id).await?)
}

#[tauri::command]
pub async fn mc_history_clear(state: S<'_>, server_id: String) -> AppResult<()> {
    state.vault().await?;
    Ok(state.db.minecraft_history_clear(&server_id).await?)
}

/// Command names from `help` pages ("/name: description" lines).
fn parse_help(text: &str) -> (Vec<String>, Option<u32>) {
    let t = strip_colors(text);
    let mut names = Vec::new();
    let mut pages = None;
    for line in t.lines().map(str::trim) {
        if let Some(rest) = line.strip_prefix('/') {
            // "/essentials:home: Teleports" → "essentials:home" (the last
            // colon separates the description, namespaces keep theirs).
            let word: String = rest.chars().take_while(|c| !c.is_whitespace()).collect();
            let name = word.trim_end_matches(':').to_string();
            if !name.is_empty() {
                names.push(name);
            }
        }
        // "--------- Help: Index (1/7) ---------"
        if let Some((_, after)) = line.split_once('(')
            && let Some((_, total)) = after.split_once('/')
            && let Some(n) = total.split(')').next().and_then(|n| n.trim().parse().ok())
        {
            pages = Some(n);
        }
    }
    (names, pages)
}

/// Commands for autocompletion: the cached list, or (with `refresh`) read
/// again from the server's `help` pages (plugins included).
#[tauri::command]
pub async fn mc_completions(
    state: S<'_>,
    server_id: String,
    refresh: bool,
) -> AppResult<Vec<String>> {
    state.vault().await?;
    let st = state.inner().clone();
    if !refresh {
        return Ok(st.db.minecraft_completions(&server_id).await?);
    }
    let server = st.db.minecraft_server(&server_id).await?;
    let mut rcon = open(&st, &server).await?;
    let first = rcon.command("help").await.map_err(rcon_err)?;
    let (mut names, pages) = parse_help(&first);
    for page in 2..=pages.unwrap_or(1).min(30) {
        let text = rcon
            .command(&format!("help {page}"))
            .await
            .map_err(rcon_err)?;
        names.extend(parse_help(&text).0);
    }
    names.sort();
    names.dedup();
    st.db.set_minecraft_completions(&server_id, &names).await?;
    Ok(names)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_list_tps_and_help() {
        let (online, max, players) =
            parse_list("There are 2 of a max of 20 players online: §aZulu, Kiitos");
        assert_eq!((online, max), (Some(2), Some(20)));
        assert_eq!(players, ["Zulu", "Kiitos"]);
        assert_eq!(
            parse_list("There are 0 of a max of 20 players online: ").2,
            Vec::<String>::new()
        );
        assert_eq!(
            parse_tps("§6TPS from last 1m, 5m, 15m: §a*20.0, §a19.98, §a20.0"),
            [20.0, 19.98, 20.0]
        );
        let (names, pages) = parse_help(
            "§e--------- §fHelp: Index (1/3) §e---------\n/advancement: Gives advancements\n/pawcore reload: Recarga\n/essentials:home: Teleports\nnot a command",
        );
        assert_eq!(names, ["advancement", "pawcore", "essentials:home"]);
        assert_eq!(pages, Some(3));
    }
}
