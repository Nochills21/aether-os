//! Client for the local Aether AI server.
//!
//! Aether AI runs `llama-server` on loopback (`aether-ai serve` starts it on
//! 127.0.0.1:8137). This module is the only way the shell talks to a model:
//! plain HTTP/1.1 over a loopback socket, no TLS, no redirects, no other host.
//! Requests run on a worker thread so the desktop never waits on a token.
//!
//! Override the address with `AETHER_AI_SERVER=127.0.0.1:PORT`. A non-loopback
//! address is refused: there is no cloud fallback.

use std::io::{Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::time::{Duration, Instant};

pub const DEFAULT_SERVER: &str = "127.0.0.1:8137";

/// The configured loopback endpoint, or the default one.
pub fn endpoint() -> String {
    std::env::var("AETHER_AI_SERVER")
        .ok()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| DEFAULT_SERVER.to_string())
}

/// Parse `host:port` and accept loopback only. `http://` is tolerated so a
/// pasted URL does not confuse anyone, but routes and remote hosts are refused.
pub fn parse_endpoint(endpoint: &str) -> Result<(String, u16), String> {
    let trimmed = endpoint.trim().trim_start_matches("http://").trim_end_matches('/');
    let (host, port) = trimmed
        .rsplit_once(':')
        .ok_or_else(|| format!("AETHER_AI_SERVER must be host:port (got '{endpoint}')."))?;
    let host = host.trim_matches(|c| c == '[' || c == ']');
    if !matches!(host, "127.0.0.1" | "localhost" | "::1") {
        return Err(format!(
            "Aether AI only talks to a local model on this computer. '{host}' is not loopback; nothing was sent."
        ));
    }
    let port: u16 = port.parse().map_err(|_| format!("AETHER_AI_SERVER has no valid port (got '{endpoint}')."))?;
    if port == 0 {
        return Err("AETHER_AI_SERVER port must not be 0.".into());
    }
    Ok((if host == "localhost" { "127.0.0.1".to_string() } else { host.to_string() }, port))
}

fn request(method: &str, path: &str, body: Option<&str>, connect_timeout: Duration, read_timeout: Duration) -> Result<(u16, String), String> {
    let (host, port) = parse_endpoint(&endpoint())?;
    let addr = (host.as_str(), port)
        .to_socket_addrs()
        .map_err(|error| format!("The local AI address {host}:{port} is not usable: {error}"))?
        .next()
        .ok_or_else(|| format!("The local AI address {host}:{port} did not resolve."))?;
    let mut stream = TcpStream::connect_timeout(&addr, connect_timeout).map_err(|_| {
        format!(
            "Local AI is not running at {host}:{port}. Start it with `aether-ai serve`, then try again."
        )
    })?;
    let _ = stream.set_read_timeout(Some(read_timeout));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(5)));
    let body = body.unwrap_or("");
    let head = format!(
        "{method} {path} HTTP/1.1\r\nHost: {host}:{port}\r\nAccept: application/json\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    );
    stream.write_all(head.as_bytes()).and_then(|()| stream.write_all(body.as_bytes())).map_err(|error| format!("The local AI server did not accept the request: {error}"))?;
    let mut raw = Vec::new();
    stream.read_to_end(&mut raw).map_err(|error| format!("The local AI server stopped before answering: {error}"))?;
    let text = String::from_utf8_lossy(&raw).to_string();
    let (head, rest) = text.split_once("\r\n\r\n").ok_or_else(|| "The local AI server sent an incomplete reply.".to_string())?;
    let status: u16 = head
        .lines()
        .next()
        .and_then(|line| line.split_whitespace().nth(1))
        .and_then(|code| code.parse().ok())
        .ok_or_else(|| "The local AI server sent no HTTP status.".to_string())?;
    let chunked = head.to_ascii_lowercase().contains("transfer-encoding: chunked");
    let body = if chunked { decode_chunked(rest) } else { rest.to_string() };
    Ok((status, body))
}

/// Minimal chunked-transfer decoder: llama-server can stream chunks even for a
/// one-shot completion.
fn decode_chunked(mut rest: &str) -> String {
    let mut out = String::new();
    loop {
        let Some((size_line, tail)) = rest.split_once("\r\n") else { break };
        let size = usize::from_str_radix(size_line.trim().split(';').next().unwrap_or("0"), 16).unwrap_or(0);
        if size == 0 {
            break;
        }
        if tail.len() < size {
            out.push_str(tail);
            break;
        }
        out.push_str(&tail[..size]);
        rest = tail[size..].strip_prefix("\r\n").unwrap_or(&tail[size..]);
    }
    out
}

/// True when the local server answers its health check. Short timeout: the
/// desktop asks this only when someone presses a button.
pub fn reachable() -> bool {
    matches!(request("GET", "/health", None, Duration::from_millis(350), Duration::from_millis(700)), Ok((200, _)))
}

/// Wrap the prompt in the Qwen chat template the bundled model expects.
pub fn chat_prompt(system: &str, user: &str) -> String {
    format!("<|im_start|>system\n{system}<|im_end|>\n<|im_start|>user\n{user}<|im_end|>\n<|im_start|>assistant\n")
}

/// One completion from the local llama-server `/completion` endpoint.
pub fn complete(system: &str, user: &str, max_tokens: u32) -> Result<String, String> {
    let payload = serde_json::json!({
        "prompt": chat_prompt(system, user),
        "n_predict": max_tokens,
        "temperature": 0.2,
        "top_p": 0.9,
        "repeat_penalty": 1.05,
        "cache_prompt": false,
        "stop": ["<|im_end|>", "<|endoftext|>"],
    });
    let (status, body) = request("POST", "/completion", Some(&payload.to_string()), Duration::from_secs(2), Duration::from_secs(180))?;
    if status != 200 {
        return Err(format!("The local AI server answered with HTTP {status}. Run `aether-ai serve` again and check its log."));
    }
    let parsed: serde_json::Value = serde_json::from_str(&body).map_err(|_| "The local AI server sent a reply that was not JSON.".to_string())?;
    let content = parsed.get("content").and_then(|value| value.as_str()).unwrap_or("").trim().to_string();
    if content.is_empty() {
        return Err("The local model returned an empty answer. Try again with shorter notes or tasks.".into());
    }
    Ok(content)
}

/// A completion running on a worker thread. Poll it with `try_take`.
pub struct Job {
    rx: Receiver<Result<String, String>>,
    started: Instant,
    pub label: &'static str,
}

impl Job {
    pub fn spawn(label: &'static str, system: &'static str, user: String, max_tokens: u32) -> Job {
        let (tx, rx) = mpsc::channel();
        let system = system.to_string();
        std::thread::spawn(move || {
            let result = complete(&system, &user, max_tokens);
            let _ = tx.send(result);
        });
        Job { rx, started: Instant::now(), label }
    }

    /// `None` while the model is still working; `Some(result)` once, then the
    /// channel is empty again.
    pub fn try_take(&mut self) -> Option<Result<String, String>> {
        match self.rx.try_recv() {
            Ok(result) => Some(result),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => Some(Err("The local AI request stopped before it finished.".into())),
        }
    }

    pub fn elapsed_secs(&self) -> u64 {
        self.started.elapsed().as_secs()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_loopback_servers_are_accepted() {
        assert_eq!(parse_endpoint("127.0.0.1:8137"), Ok(("127.0.0.1".to_string(), 8137)));
        assert_eq!(parse_endpoint("http://localhost:9000/"), Ok(("127.0.0.1".to_string(), 9000)));
        assert_eq!(parse_endpoint("[::1]:8137"), Ok(("::1".to_string(), 8137)));
        let remote = parse_endpoint("192.168.1.20:8137").unwrap_err();
        assert!(remote.contains("not loopback"));
        assert!(parse_endpoint("api.example.com:443").is_err());
        assert!(parse_endpoint("127.0.0.1").is_err());
        assert!(parse_endpoint("127.0.0.1:0").is_err());
    }

    #[test]
    fn chat_prompt_uses_the_model_template() {
        let prompt = chat_prompt("You plan tasks.", "Plan today.");
        assert!(prompt.starts_with("<|im_start|>system\nYou plan tasks.<|im_end|>"));
        assert!(prompt.contains("<|im_start|>user\nPlan today.<|im_end|>"));
        assert!(prompt.ends_with("<|im_start|>assistant\n"));
    }

    #[test]
    fn chunked_replies_are_joined() {
        assert_eq!(decode_chunked("5\r\nhello\r\n6\r\n world\r\n0\r\n\r\n"), "hello world");
    }
}
