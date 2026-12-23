//! Interactive shells (PTY) over SSH.

use std::collections::BTreeMap;

use russh::ChannelMsg;
use tokio::sync::mpsc;

use crate::client::SshConnection;
use crate::{Result, SshError};

/// Events produced by a running shell.
#[derive(Debug)]
pub enum ShellEvent {
    Output(Vec<u8>),
    Exit(Option<u32>),
}

/// Commands accepted by a running shell.
#[derive(Debug)]
pub enum ShellInput {
    Data(Vec<u8>),
    Resize { cols: u32, rows: u32 },
    Close,
}

/// Opens a shell and spawns a task that pumps data both ways.
/// Returns the input sender; events go to `events`.
pub async fn open_shell(
    conn: &SshConnection,
    cols: u32,
    rows: u32,
    env: &BTreeMap<String, String>,
    startup_command: Option<&str>,
    events: mpsc::UnboundedSender<ShellEvent>,
) -> Result<mpsc::UnboundedSender<ShellInput>> {
    open_terminal(conn, cols, rows, env, startup_command, None, events).await
}

/// Runs `command` in a terminal (PTY) instead of the login shell, pumping
/// data like [`open_shell`].
pub async fn open_command(
    conn: &SshConnection,
    cols: u32,
    rows: u32,
    command: &str,
    events: mpsc::UnboundedSender<ShellEvent>,
) -> Result<mpsc::UnboundedSender<ShellInput>> {
    open_terminal(
        conn,
        cols,
        rows,
        &BTreeMap::new(),
        None,
        Some(command),
        events,
    )
    .await
}

async fn open_terminal(
    conn: &SshConnection,
    cols: u32,
    rows: u32,
    env: &BTreeMap<String, String>,
    startup_command: Option<&str>,
    exec: Option<&str>,
    events: mpsc::UnboundedSender<ShellEvent>,
) -> Result<mpsc::UnboundedSender<ShellInput>> {
    let ch = conn.session_channel().await?;
    if conn.agent_forwarding {
        let _ = ch.agent_forward(false).await;
    }
    for (k, v) in env {
        let _ = ch.set_env(false, k.as_str(), v.as_str()).await;
    }
    ch.request_pty(true, "xterm-256color", cols, rows, 0, 0, &[])
        .await?;
    match exec {
        // A program in the terminal instead of the login shell (docker exec).
        Some(cmd) => ch.exec(true, cmd).await?,
        None => {
            ch.request_shell(true).await?;
            if let Some(cmd) = startup_command.filter(|c| !c.trim().is_empty()) {
                ch.data(format!("{cmd}\n").as_bytes()).await?;
            }
        }
    }
    let (tx, mut rx) = mpsc::unbounded_channel::<ShellInput>();
    let (mut read, write) = ch.split();
    tokio::spawn(async move {
        let mut code = None;
        loop {
            tokio::select! {
                msg = read.wait() => match msg {
                    Some(ChannelMsg::Data { data }) | Some(ChannelMsg::ExtendedData { data, .. }) => {
                        if events.send(ShellEvent::Output(data.to_vec())).is_err() { break; }
                    }
                    Some(ChannelMsg::ExitStatus { exit_status }) => code = Some(exit_status),
                    Some(ChannelMsg::Close) | None => break,
                    Some(_) => {}
                },
                input = rx.recv() => match input {
                    Some(ShellInput::Data(d)) => { if write.data(&d[..]).await.is_err() { break; } }
                    Some(ShellInput::Resize { cols, rows }) => { let _ = write.window_change(cols, rows, 0, 0).await; }
                    Some(ShellInput::Close) | None => { let _ = write.close().await; break; }
                },
            }
        }
        let _ = events.send(ShellEvent::Exit(code));
    });
    Ok(tx)
}

impl SshConnection {
    /// Convenience to check liveness before opening a shell.
    pub fn ensure_open(&self) -> Result<()> {
        if self.is_closed() {
            Err(SshError::Closed)
        } else {
            Ok(())
        }
    }
}
