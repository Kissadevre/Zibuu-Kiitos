//! Source RCON client (the protocol Minecraft servers speak), over any
//! async stream: a TCP connection or an SSH `direct-tcpip` channel.
//!
//! Packet: length (i32 LE, of what follows), request id (i32 LE), type
//! (i32 LE), body (ASCII/UTF-8), two NUL bytes. Types: 3 login, 2 command,
//! 0 response. Minecraft splits responses longer than 4096 bytes into
//! several packets with the same id and no end marker. After a full-size
//! fragment the client sends a marker packet of an unknown type: the server
//! answers it ("Unknown request") only after the whole response, so the
//! marker's answer is where the response ends.

use std::time::Duration;

use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};

const LOGIN: i32 = 3;
const COMMAND: i32 = 2;
/// A type the server does not handle: its answer marks the end of a
/// fragmented response.
const MARKER: i32 = 0;
/// Largest whole response accepted.
pub const MAX_RESPONSE: usize = 1024 * 1024;
/// Largest command a Minecraft server accepts.
pub const MAX_COMMAND: usize = 1446;
/// Fragment size used by Minecraft for long responses.
const FRAGMENT: usize = 4096;
/// Largest packet read: Minecraft splits at 4096 Java characters, up to
/// three UTF-8 bytes each, plus headers.
const MAX_PACKET: usize = 4096 * 3 + 64;

#[derive(Debug, thiserror::Error)]
pub enum RconError {
    #[error("io: {0}")]
    Io(#[from] std::io::Error),
    #[error("wrong RCON password")]
    Auth,
    #[error("the server did not answer in time")]
    Timeout,
    #[error("malformed packet")]
    Protocol,
    #[error("command too long (max {MAX_COMMAND} bytes)")]
    TooLong,
    #[error("response too large (max {MAX_RESPONSE} bytes)")]
    ResponseTooLarge,
}

impl RconError {
    pub fn code(&self) -> &'static str {
        match self {
            RconError::Io(_) => "rcon_io",
            RconError::Auth => "rcon_auth",
            RconError::Timeout => "rcon_timeout",
            RconError::Protocol => "rcon_protocol",
            RconError::TooLong => "rcon_too_long",
            RconError::ResponseTooLarge => "rcon_protocol",
        }
    }
}

pub type Result<T> = std::result::Result<T, RconError>;

/// An authenticated RCON session.
pub struct Rcon<S> {
    stream: S,
    next_id: i32,
    timeout: Duration,
}

fn encode(id: i32, kind: i32, body: &str) -> Vec<u8> {
    let len = 4 + 4 + body.len() + 2;
    let mut p = Vec::with_capacity(4 + len);
    p.extend_from_slice(&(len as i32).to_le_bytes());
    p.extend_from_slice(&id.to_le_bytes());
    p.extend_from_slice(&kind.to_le_bytes());
    p.extend_from_slice(body.as_bytes());
    p.extend_from_slice(&[0, 0]);
    p
}

async fn read_packet<S: AsyncRead + Unpin>(stream: &mut S) -> Result<(i32, i32, Vec<u8>)> {
    let len = stream.read_i32_le().await? as i64;
    if !(10..=MAX_PACKET as i64).contains(&len) {
        return Err(RconError::Protocol);
    }
    let mut buf = vec![0u8; len as usize];
    stream.read_exact(&mut buf).await?;
    let id = i32::from_le_bytes(buf[0..4].try_into().map_err(|_| RconError::Protocol)?);
    let kind = i32::from_le_bytes(buf[4..8].try_into().map_err(|_| RconError::Protocol)?);
    let body = buf[8..buf.len() - 2].to_vec();
    Ok((id, kind, body))
}

impl<S: AsyncRead + AsyncWrite + Unpin> Rcon<S> {
    /// Logs in with `password`; `timeout` applies to every answer.
    pub async fn login(mut stream: S, password: &str, timeout: Duration) -> Result<Self> {
        let id = 1;
        // The whole exchange (write and answer) within `timeout`.
        let (got, _, _) = tokio::time::timeout(timeout, async {
            // The login packet carries the password: wiped when dropped.
            let packet = zeroize::Zeroizing::new(encode(id, LOGIN, password));
            stream.write_all(&packet).await?;
            stream.flush().await?;
            read_packet(&mut stream).await
        })
        .await
        .map_err(|_| RconError::Timeout)??;
        // A failed login answers with request id -1.
        if got != id {
            return Err(RconError::Auth);
        }
        Ok(Self {
            stream,
            next_id: 2,
            timeout,
        })
    }

    fn next(&mut self) -> i32 {
        let id = self.next_id;
        self.next_id = self.next_id.wrapping_add(1).max(2);
        id
    }

    async fn read(&mut self) -> Result<(i32, i32, Vec<u8>)> {
        read_packet(&mut self.stream).await
    }

    /// Runs a command and returns its whole answer (Minecraft colour codes
    /// `§x` included). The whole operation — writes and every fragment —
    /// must finish within the session's timeout; after a timeout the stream
    /// may be mid-packet, so callers open a new session.
    pub async fn command(&mut self, command: &str) -> Result<String> {
        if command.len() > MAX_COMMAND {
            return Err(RconError::TooLong);
        }
        if command.contains('\0') {
            return Err(RconError::Protocol);
        }
        let timeout = self.timeout;
        tokio::time::timeout(timeout, self.exchange(command))
            .await
            .map_err(|_| RconError::Timeout)?
    }

    async fn exchange(&mut self, command: &str) -> Result<String> {
        let id = self.next();
        self.stream.write_all(&encode(id, COMMAND, command)).await?;
        self.stream.flush().await?;
        let (got, _, part) = self.read().await?;
        if got != id {
            return Err(RconError::Protocol);
        }
        let mut body = part;
        if body.len() >= FRAGMENT {
            // Maybe more fragments: the marker's answer comes after them.
            let marker = self.next();
            self.stream.write_all(&encode(marker, MARKER, "")).await?;
            self.stream.flush().await?;
            loop {
                let (got, _, part) = self.read().await?;
                if got == marker {
                    break;
                }
                if got != id {
                    return Err(RconError::Protocol);
                }
                if body.len() + part.len() > MAX_RESPONSE {
                    return Err(RconError::ResponseTooLarge);
                }
                body.extend_from_slice(&part);
            }
        }
        Ok(String::from_utf8_lossy(&body).into_owned())
    }
}

/// Removes Minecraft colour and format codes (`§x`).
pub fn strip_colors(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if c == '§' {
            chars.next();
        } else {
            out.push(c);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::duplex;

    /// A fake server: password "pw"; `echo X` answers X; `big` answers 9000
    /// bytes in fragments.
    async fn server(mut s: tokio::io::DuplexStream) {
        loop {
            let Ok((id, kind, body)) = read_packet(&mut s).await else {
                return;
            };
            let body = String::from_utf8_lossy(&body).into_owned();
            if kind == LOGIN {
                let reply_id = if body == "pw" { id } else { -1 };
                s.write_all(&encode(reply_id, 2, "")).await.unwrap();
                continue;
            }
            if kind == MARKER {
                s.write_all(&encode(id, 0, "Unknown request 0"))
                    .await
                    .unwrap();
                continue;
            }
            if body == "big" || body == "slow" {
                let text = "x".repeat(9000);
                for (i, chunk) in text.as_bytes().chunks(FRAGMENT).enumerate() {
                    if body == "slow" && i > 0 {
                        tokio::time::sleep(Duration::from_millis(400)).await;
                    }
                    s.write_all(&encode(id, 0, std::str::from_utf8(chunk).unwrap()))
                        .await
                        .unwrap();
                }
            } else if body == "accents" {
                // 3000 two-byte characters: one fragment of 6000 bytes.
                s.write_all(&encode(id, 0, &"é".repeat(3000)))
                    .await
                    .unwrap();
            } else if body == "endless" {
                let chunk = "y".repeat(FRAGMENT);
                for _ in 0..(MAX_RESPONSE / FRAGMENT + 2) {
                    if s.write_all(&encode(id, 0, &chunk)).await.is_err() {
                        return;
                    }
                }
            } else {
                let answer = body.strip_prefix("echo ").unwrap_or("§cUnknown command");
                s.write_all(&encode(id, 0, answer)).await.unwrap();
            }
        }
    }

    #[tokio::test]
    async fn login_commands_and_fragments() {
        let (a, b) = duplex(64 * 1024);
        tokio::spawn(server(b));
        let mut rcon = Rcon::login(a, "pw", Duration::from_secs(2)).await.unwrap();
        assert_eq!(rcon.command("echo hola mundo").await.unwrap(), "hola mundo");
        assert_eq!(rcon.command("big").await.unwrap().len(), 9000);
        // Fragments slower than any fixed wait still arrive whole.
        assert_eq!(rcon.command("slow").await.unwrap().len(), 9000);
        assert_eq!(rcon.command("accents").await.unwrap().chars().count(), 3000);
        // The session stays aligned: the next command reads its own answer.
        assert_eq!(rcon.command("echo after").await.unwrap(), "after");
        assert_eq!(
            strip_colors(&rcon.command("nope").await.unwrap()),
            "Unknown command"
        );
        assert!(matches!(
            rcon.command(&"a".repeat(2000)).await,
            Err(RconError::TooLong)
        ));
    }

    #[tokio::test]
    async fn empty_fragments_cannot_stall_forever() {
        let (a, mut b) = duplex(64 * 1024);
        tokio::spawn(async move {
            // Login, then a full fragment followed by endless empty ones.
            let (id, _, _) = read_packet(&mut b).await.unwrap();
            b.write_all(&encode(id, 2, "")).await.unwrap();
            let (id, _, _) = read_packet(&mut b).await.unwrap();
            b.write_all(&encode(id, 0, &"z".repeat(FRAGMENT)))
                .await
                .unwrap();
            loop {
                if b.write_all(&encode(id, 0, "")).await.is_err() {
                    return;
                }
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
        });
        let mut rcon = Rcon::login(a, "pw", Duration::from_millis(500))
            .await
            .unwrap();
        assert!(matches!(rcon.command("x").await, Err(RconError::Timeout)));
    }

    #[tokio::test]
    async fn endless_responses_are_bounded() {
        let (a, b) = duplex(64 * 1024);
        tokio::spawn(server(b));
        let mut rcon = Rcon::login(a, "pw", Duration::from_secs(2)).await.unwrap();
        assert!(matches!(
            rcon.command("endless").await,
            Err(RconError::ResponseTooLarge)
        ));
    }

    #[tokio::test]
    async fn wrong_password_is_reported() {
        let (a, b) = duplex(4096);
        tokio::spawn(server(b));
        assert!(matches!(
            Rcon::login(a, "bad", Duration::from_secs(2)).await,
            Err(RconError::Auth)
        ));
    }

    #[test]
    fn strips_color_codes() {
        assert_eq!(strip_colors("§aTPS: §f20.0"), "TPS: 20.0");
    }
}
