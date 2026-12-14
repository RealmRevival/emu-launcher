// SPDX-License-Identifier: AGPL-3.0-only
//! Unified HTTP JSON client for emulator server status and GM command execution.
//!
//! Every game server exposes two lightweight HTTP endpoints on its status/bridge port:
//! - `GET /api/status` -> [`ServerStatus`] (or any game-specific type via [`GmBridgeClient::status_as`])
//! - `POST /api/gm/command` with [`GmCommandRequest`] -> [`GmCommandReply`]

use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::{io, time::Duration};

const DEFAULT_TIMEOUT: Duration = Duration::from_secs(3);

fn default_true() -> bool {
    true
}

/// Minimal online character entry reported by `GET /api/status`.
///
/// Games that expose extra fields (level, zone, quests, client port, etc.)
/// should define their own types and call [`GmBridgeClient::status_as`].
#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
pub struct OnlinePlayer {
    pub name: String,
}

/// Minimal snapshot returned by `GET /api/status`.
#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(bound(deserialize = "P: Deserialize<'de>"))]
pub struct ServerStatus<P = OnlinePlayer> {
    #[serde(default)]
    pub server: String,
    #[serde(default = "Vec::new")]
    pub players: Vec<P>,
}

/// Payload sent to `POST /api/gm/command`.
#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
pub struct GmCommandRequest {
    /// Target character name; empty lets the server pick the first online player.
    #[serde(default)]
    pub player: String,
    /// Optional numeric character ID when known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub char_id: Option<i64>,
    /// Full GM command line to execute.
    pub command: String,
}

/// Response returned by `POST /api/gm/command`.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct GmCommandReply {
    #[serde(default = "default_true")]
    pub ok: bool,
    #[serde(default)]
    pub message: String,
}

/// Synchronous HTTP JSON client for the shared emulator GM bridge protocol.
#[derive(Clone, Debug)]
pub struct GmBridgeClient {
    base_url: String,
    timeout: Duration,
}

impl GmBridgeClient {
    /// Connects to `http://127.0.0.1:{port}`.
    pub fn localhost(port: u16) -> Self {
        Self::new("127.0.0.1", port)
    }

    /// Connects to `http://{host}:{port}`.
    pub fn new(host: impl Into<String>, port: u16) -> Self {
        let host = host.into();
        let trimmed = host.trim().trim_end_matches('/');
        let base_url = if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
            format!("{trimmed}:{port}")
        } else {
            format!("http://{trimmed}:{port}")
        };
        Self {
            base_url,
            timeout: DEFAULT_TIMEOUT,
        }
    }

    pub fn timeout(mut self, timeout: Duration) -> Self {
        self.timeout = timeout;
        self
    }

    fn agent(&self) -> ureq::Agent {
        ureq::Agent::config_builder()
            .timeout_global(Some(self.timeout))
            .http_status_as_error(false)
            .build()
            .into()
    }

    /// Queries `GET /api/status` and decodes the minimal [`ServerStatus`].
    pub fn status(&self) -> io::Result<ServerStatus> {
        self.status_as()
    }

    /// Queries `GET /api/status` and decodes a game-specific status payload `T`.
    pub fn status_as<T: DeserializeOwned>(&self) -> io::Result<T> {
        let url = format!("{}/api/status", self.base_url);
        let mut response = self
            .agent()
            .get(&url)
            .call()
            .map_err(|e| io::Error::other(format!("GM bridge status failed: {e}")))?;
        let code = response.status().as_u16();
        let body = response
            .body_mut()
            .read_to_string()
            .map_err(|e| io::Error::other(format!("GM bridge status read failed: {e}")))?;
        if !(200..300).contains(&code) {
            return Err(io::Error::other(format!(
                "GM bridge status HTTP {code}: {}",
                body.trim()
            )));
        }
        serde_json::from_str(&body)
            .map_err(|e| io::Error::other(format!("Invalid GM bridge status JSON: {e}")))
    }

    /// Sends a GM command targeting `player` (pass `""` for auto-target).
    pub fn send_command(&self, player: &str, command: &str) -> io::Result<GmCommandReply> {
        self.send_request(&GmCommandRequest {
            player: player.to_string(),
            char_id: None,
            command: command.to_string(),
        })
    }

    /// Sends a structured [`GmCommandRequest`] to `POST /api/gm/command`.
    pub fn send_request(&self, request: &GmCommandRequest) -> io::Result<GmCommandReply> {
        let url = format!("{}/api/gm/command", self.base_url);
        let payload = serde_json::to_string(request)
            .map_err(|e| io::Error::other(format!("Failed to serialize GM request: {e}")))?;
        let mut response = self
            .agent()
            .post(&url)
            .header("Content-Type", "application/json")
            .send(&payload)
            .map_err(|e| io::Error::other(format!("GM bridge command failed: {e}")))?;
        let code = response.status().as_u16();
        let body = response
            .body_mut()
            .read_to_string()
            .map_err(|e| io::Error::other(format!("GM bridge reply read failed: {e}")))?;
        if let Ok(mut reply) = serde_json::from_str::<GmCommandReply>(&body) {
            if !(200..300).contains(&code) {
                reply.ok = false;
            }
            return Ok(reply);
        }
        if (200..300).contains(&code) {
            Ok(GmCommandReply {
                ok: true,
                message: body.trim().to_string(),
            })
        } else {
            Ok(GmCommandReply {
                ok: false,
                message: format!("HTTP {code}: {}", body.trim()),
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        io::{Read, Write},
        net::TcpListener,
        thread,
    };

    fn serve_once(response_body: &'static str, status_line: &'static str) -> u16 {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        thread::spawn(move || {
            if let Ok((mut stream, _)) = listener.accept() {
                let mut req = Vec::new();
                let mut buf = [0u8; 4096];
                let mut expected_total: Option<usize> = None;
                while let Ok(n) = stream.read(&mut buf) {
                    if n == 0 {
                        break;
                    }
                    req.extend_from_slice(&buf[..n]);
                    if expected_total.is_none()
                        && let Some(pos) = req.windows(4).position(|w| w == b"\r\n\r\n")
                    {
                        let headers = String::from_utf8_lossy(&req[..pos]);
                        let content_len = headers
                            .lines()
                            .find_map(|l| {
                                let (k, v) = l.split_once(':')?;
                                k.eq_ignore_ascii_case("content-length")
                                    .then(|| v.trim().parse::<usize>().ok())?
                            })
                            .unwrap_or(0);
                        expected_total = Some(pos + 4 + content_len);
                    }
                    if let Some(total) = expected_total
                        && req.len() >= total
                    {
                        break;
                    }
                }
                let resp = format!(
                    "HTTP/1.1 {status_line}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{response_body}",
                    response_body.len()
                );
                let _ = stream.write_all(resp.as_bytes());
                let _ = stream.flush();
                let _ = stream.shutdown(std::net::Shutdown::Both);
            }
        });
        port
    }

    #[test]
    fn parses_status_and_exec_replies() {
        let status_port = serve_once(
            r#"{"server":"TestEmu","players":[{"name":"Alice","level":60}],"extra":"ignored"}"#,
            "200 OK",
        );
        let client = GmBridgeClient::localhost(status_port);
        let status = client.status().unwrap();
        assert_eq!(status.server, "TestEmu");
        assert_eq!(status.players.len(), 1);
        assert_eq!(status.players[0].name, "Alice");

        #[derive(Deserialize)]
        struct CustomPlayer {
            name: String,
            level: i32,
        }
        let custom_port = serve_once(
            r#"{"server":"TestEmu","players":[{"name":"Alice","level":60}]}"#,
            "200 OK",
        );
        let custom: ServerStatus<CustomPlayer> =
            GmBridgeClient::localhost(custom_port).status_as().unwrap();
        assert_eq!(custom.players[0].name, "Alice");
        assert_eq!(custom.players[0].level, 60);

        let cmd_port = serve_once(r#"{"message":"Granted 1000 gold."}"#, "200 OK");
        let reply = GmBridgeClient::localhost(cmd_port)
            .send_command("Alice", "!gold 1000")
            .unwrap();
        assert!(reply.ok);
        assert_eq!(reply.message, "Granted 1000 gold.");
    }
}
