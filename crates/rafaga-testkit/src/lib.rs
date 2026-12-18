//! Test helpers: a tiny HTTP/1.1 file server with `Range` support, throttling
//! and switchable validators, used by engine and CLI tests.

use std::net::SocketAddr;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

/// Deterministic pseudo-random content of `len` bytes (xorshift), so tests can
/// compare files without storing fixtures.
pub fn test_content(len: usize, seed: u64) -> Vec<u8> {
    let mut x = seed | 1;
    (0..len)
        .map(|_| {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            (x >> 24) as u8
        })
        .collect()
}

/// Server behavior, changeable while the server runs.
#[derive(Debug, Clone)]
pub struct ServerConfig {
    /// Honor `Range` requests (206). When false, always answers 200 with the full body.
    pub accept_ranges: bool,
    /// Bytes per second per connection; `None` means unthrottled.
    pub rate: Option<u64>,
    /// `ETag` header value, if any.
    pub etag: Option<String>,
    /// `Last-Modified` header value, if any.
    pub last_modified: Option<String>,
    /// `Content-Disposition` header value, if any.
    pub content_disposition: Option<String>,
    /// Omit `Content-Length` on full (200) responses.
    pub hide_length: bool,
}

impl Default for ServerConfig {
    fn default() -> Self {
        Self {
            accept_ranges: true,
            rate: None,
            etag: Some("\"v1\"".into()),
            last_modified: Some("Wed, 16 Dec 2026 10:00:00 GMT".into()),
            content_disposition: None,
            hide_length: false,
        }
    }
}

struct Shared {
    content: Mutex<Arc<Vec<u8>>>,
    config: Mutex<ServerConfig>,
    requests: AtomicU64,
    connections: AtomicU64,
    stop: AtomicBool,
}

/// A running test server. Dropping it stops accepting new connections.
pub struct TestServer {
    addr: SocketAddr,
    shared: Arc<Shared>,
}

impl TestServer {
    /// Starts a server on 127.0.0.1 with a random port, serving `content` at any path.
    pub async fn start(content: Vec<u8>, config: ServerConfig) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
        let addr = listener.local_addr().expect("addr");
        let shared = Arc::new(Shared {
            content: Mutex::new(Arc::new(content)),
            config: Mutex::new(config),
            requests: AtomicU64::new(0),
            connections: AtomicU64::new(0),
            stop: AtomicBool::new(false),
        });
        let s = shared.clone();
        tokio::spawn(async move {
            while !s.stop.load(Ordering::Relaxed) {
                let Ok((stream, _)) = listener.accept().await else {
                    continue;
                };
                s.connections.fetch_add(1, Ordering::Relaxed);
                let s = s.clone();
                tokio::spawn(async move {
                    let _ = handle(stream, s).await;
                });
            }
        });
        Self { addr, shared }
    }

    /// URL of a file on this server, e.g. `url("file.bin")`.
    pub fn url(&self, path: &str) -> String {
        format!("http://{}/{}", self.addr, path.trim_start_matches('/'))
    }

    /// Replaces the served content.
    pub fn set_content(&self, content: Vec<u8>) {
        *self.shared.content.lock().unwrap() = Arc::new(content);
    }

    /// Changes the server behavior.
    pub fn update_config(&self, f: impl FnOnce(&mut ServerConfig)) {
        f(&mut self.shared.config.lock().unwrap());
    }

    /// Total requests served.
    pub fn requests(&self) -> u64 {
        self.shared.requests.load(Ordering::Relaxed)
    }

    /// Total TCP connections accepted.
    pub fn connections(&self) -> u64 {
        self.shared.connections.load(Ordering::Relaxed)
    }
}

impl Drop for TestServer {
    fn drop(&mut self) {
        self.shared.stop.store(true, Ordering::Relaxed);
    }
}

async fn handle(mut stream: TcpStream, shared: Arc<Shared>) -> std::io::Result<()> {
    loop {
        let Some(head) = read_head(&mut stream).await? else {
            return Ok(());
        };
        shared.requests.fetch_add(1, Ordering::Relaxed);
        let content = shared.content.lock().unwrap().clone();
        let config = shared.config.lock().unwrap().clone();
        let is_head = head.starts_with("HEAD ");
        let range = header(&head, "range").and_then(|r| parse_range(&r, content.len() as u64));

        let total = content.len() as u64;
        let (status, start, end) = match range {
            Some((s, e)) if config.accept_ranges => ("206 Partial Content", s, e),
            _ => ("200 OK", 0, total.saturating_sub(1)),
        };
        let body: &[u8] = if total == 0 {
            &[]
        } else {
            &content[start as usize..=end as usize]
        };

        let mut resp = format!("HTTP/1.1 {status}\r\nContent-Type: application/octet-stream\r\n");
        if config.accept_ranges {
            resp.push_str("Accept-Ranges: bytes\r\n");
        }
        if status.starts_with("206") {
            resp.push_str(&format!("Content-Range: bytes {start}-{end}/{total}\r\n"));
        }
        let close = config.hide_length && !status.starts_with("206");
        if close {
            resp.push_str("Connection: close\r\n");
        } else {
            resp.push_str(&format!("Content-Length: {}\r\n", body.len()));
        }
        if let Some(v) = &config.etag {
            resp.push_str(&format!("ETag: {v}\r\n"));
        }
        if let Some(v) = &config.last_modified {
            resp.push_str(&format!("Last-Modified: {v}\r\n"));
        }
        if let Some(v) = &config.content_disposition {
            resp.push_str(&format!("Content-Disposition: {v}\r\n"));
        }
        resp.push_str("\r\n");
        stream.write_all(resp.as_bytes()).await?;
        if !is_head {
            send_body(&mut stream, body, config.rate).await?;
        }
        stream.flush().await?;
        if close {
            return Ok(());
        }
    }
}

async fn send_body(stream: &mut TcpStream, body: &[u8], rate: Option<u64>) -> std::io::Result<()> {
    match rate {
        None => stream.write_all(body).await,
        Some(rate) => {
            // Send in 10 ticks per second.
            let chunk = (rate / 10).max(1) as usize;
            for part in body.chunks(chunk) {
                stream.write_all(part).await?;
                stream.flush().await?;
                tokio::time::sleep(Duration::from_millis(100)).await;
            }
            Ok(())
        }
    }
}

async fn read_head(stream: &mut TcpStream) -> std::io::Result<Option<String>> {
    let mut buf = Vec::new();
    let mut byte = [0u8; 1];
    loop {
        if stream.read(&mut byte).await? == 0 {
            return Ok(None);
        }
        buf.push(byte[0]);
        if buf.ends_with(b"\r\n\r\n") {
            return Ok(Some(String::from_utf8_lossy(&buf).into_owned()));
        }
        if buf.len() > 64 * 1024 {
            return Ok(None);
        }
    }
}

fn header(head: &str, name: &str) -> Option<String> {
    head.lines().skip(1).find_map(|line| {
        let (k, v) = line.split_once(':')?;
        k.trim()
            .eq_ignore_ascii_case(name)
            .then(|| v.trim().to_string())
    })
}

/// Parses `bytes=a-b`, `bytes=a-` (single range only).
fn parse_range(value: &str, total: u64) -> Option<(u64, u64)> {
    let spec = value.strip_prefix("bytes=")?;
    let (a, b) = spec.split_once('-')?;
    let start: u64 = a.trim().parse().ok()?;
    if total == 0 || start >= total {
        return None;
    }
    let end = match b.trim() {
        "" => total - 1,
        b => b.parse::<u64>().ok()?.min(total - 1),
    };
    (start <= end).then_some((start, end))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn content_is_deterministic() {
        assert_eq!(test_content(1000, 7), test_content(1000, 7));
        assert_ne!(test_content(1000, 7), test_content(1000, 8));
    }

    #[test]
    fn parses_ranges() {
        assert_eq!(parse_range("bytes=0-0", 10), Some((0, 0)));
        assert_eq!(parse_range("bytes=5-", 10), Some((5, 9)));
        assert_eq!(parse_range("bytes=5-100", 10), Some((5, 9)));
        assert_eq!(parse_range("bytes=10-", 10), None);
    }
}
