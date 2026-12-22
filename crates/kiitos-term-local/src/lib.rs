//! Local terminal sessions (PTY on Unix, ConPTY on Windows).

use std::io::{Read, Write};
use std::sync::{Arc, Mutex};

use portable_pty::{CommandBuilder, MasterPty, PtySize, native_pty_system};
use tokio::sync::mpsc;

#[derive(Debug, thiserror::Error)]
pub enum LocalTermError {
    #[error("pty: {0}")]
    Pty(String),
}

pub type Result<T> = std::result::Result<T, LocalTermError>;

fn err(e: impl std::fmt::Display) -> LocalTermError {
    LocalTermError::Pty(e.to_string())
}

/// What to launch.
#[derive(Debug, Clone, Default)]
pub struct LocalShellSpec {
    pub program: Option<String>,
    pub args: Vec<String>,
    pub cwd: Option<String>,
    pub env: Vec<(String, String)>,
}

/// Events from a local terminal.
#[derive(Debug)]
pub enum LocalEvent {
    Output(Vec<u8>),
    Exit(Option<u32>),
}

/// A running local terminal (cheap to clone: all handles are shared).
#[derive(Clone)]
pub struct LocalTerminal {
    master: Arc<Mutex<Box<dyn MasterPty + Send>>>,
    writer: Arc<Mutex<Box<dyn Write + Send>>>,
    child: Arc<Mutex<Box<dyn portable_pty::Child + Send + Sync>>>,
}

/// The default shell of the platform.
pub fn default_shell() -> String {
    #[cfg(windows)]
    {
        "powershell.exe".to_string()
    }
    #[cfg(not(windows))]
    {
        std::env::var("SHELL").unwrap_or_else(|_| "/bin/sh".to_string())
    }
}

impl LocalTerminal {
    /// Spawns the shell; output is sent to `events` from a blocking reader thread.
    pub fn spawn(
        spec: &LocalShellSpec,
        cols: u16,
        rows: u16,
        events: mpsc::UnboundedSender<LocalEvent>,
    ) -> Result<Self> {
        let pty = native_pty_system();
        let pair = pty
            .openpty(PtySize {
                rows,
                cols,
                pixel_width: 0,
                pixel_height: 0,
            })
            .map_err(err)?;
        let program = spec.program.clone().unwrap_or_else(default_shell);
        let mut cmd = CommandBuilder::new(program);
        cmd.args(&spec.args);
        if let Some(cwd) = spec.cwd.as_ref() {
            cmd.cwd(cwd);
        } else if let Some(home) =
            std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE"))
        {
            cmd.cwd(home);
        }
        cmd.env("TERM", "xterm-256color");
        cmd.env("COLORTERM", "truecolor");
        for (k, v) in &spec.env {
            cmd.env(k, v);
        }
        let child = pair.slave.spawn_command(cmd).map_err(err)?;
        drop(pair.slave);
        let mut reader = pair.master.try_clone_reader().map_err(err)?;
        let writer = pair.master.take_writer().map_err(err)?;
        let child = Arc::new(Mutex::new(child));
        let child_wait = child.clone();
        std::thread::spawn(move || {
            let mut buf = [0u8; 16 * 1024];
            loop {
                match reader.read(&mut buf) {
                    Ok(0) | Err(_) => break,
                    Ok(n) => {
                        if events.send(LocalEvent::Output(buf[..n].to_vec())).is_err() {
                            break;
                        }
                    }
                }
            }
            // Poll instead of blocking in wait() with the lock held, so that
            // kill() can always take the lock.
            let code = loop {
                let status = match child_wait.lock() {
                    Ok(mut c) => c.try_wait(),
                    Err(_) => break None,
                };
                match status {
                    Ok(Some(s)) => break Some(s.exit_code()),
                    Ok(None) => std::thread::sleep(std::time::Duration::from_millis(100)),
                    Err(_) => break None,
                }
            };
            let _ = events.send(LocalEvent::Exit(code));
        });
        Ok(Self {
            master: Arc::new(Mutex::new(pair.master)),
            writer: Arc::new(Mutex::new(writer)),
            child,
        })
    }

    pub fn write(&self, data: &[u8]) -> Result<()> {
        let mut w = self.writer.lock().map_err(err)?;
        w.write_all(data).map_err(err)?;
        w.flush().map_err(err)
    }

    pub fn resize(&self, cols: u16, rows: u16) -> Result<()> {
        self.master
            .lock()
            .map_err(err)?
            .resize(PtySize {
                rows,
                cols,
                pixel_width: 0,
                pixel_height: 0,
            })
            .map_err(err)
    }

    pub fn kill(&self) {
        if let Ok(mut c) = self.child.lock() {
            let _ = c.kill();
        }
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    #[tokio::test]
    async fn echo_through_pty() {
        let (tx, mut rx) = mpsc::unbounded_channel();
        let spec = LocalShellSpec {
            program: Some("/bin/sh".into()),
            ..Default::default()
        };
        let term = LocalTerminal::spawn(&spec, 80, 24, tx).unwrap();
        term.write(b"echo kiitos-$((40+2))\nexit\n").unwrap();
        let mut out = Vec::new();
        while let Some(ev) = rx.recv().await {
            match ev {
                LocalEvent::Output(d) => out.extend(d),
                LocalEvent::Exit(_) => break,
            }
        }
        assert!(String::from_utf8_lossy(&out).contains("kiitos-42"));
    }
}
