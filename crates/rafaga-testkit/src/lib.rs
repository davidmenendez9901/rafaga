//! Test helpers: a tiny HTTP/1.1 file server with `Range` support, throttling
//! and switchable validators, used by engine and CLI tests.

use std::net::SocketAddr;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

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

/// Content generated on the fly from its position, so huge files (1 GB) need no memory.
/// Byte `i` depends only on `seed` and `i`.
pub fn generated_chunk(seed: u64, offset: u64, len: usize) -> Vec<u8> {
    let mut out = Vec::with_capacity(len);
    let mut pos = offset;
    let end = offset + len as u64;
    while pos < end {
        let word = splitmix64(seed ^ (pos / 8).wrapping_mul(0x9E37_79B9_7F4A_7C15)).to_le_bytes();
        let from = (pos % 8) as usize;
        let take = (8 - from).min((end - pos) as usize);
        out.extend_from_slice(&word[from..from + take]);
        pos += take as u64;
    }
    out
}

fn splitmix64(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^ (x >> 31)
}

/// What the server serves.
#[derive(Debug, Clone)]
pub enum Content {
    /// Bytes held in memory.
    Bytes(Arc<Vec<u8>>),
    /// [`generated_chunk`] content of `len` bytes.
    Generated { len: u64, seed: u64 },
}

impl Content {
    pub fn len(&self) -> u64 {
        match self {
            Content::Bytes(b) => b.len() as u64,
            Content::Generated { len, .. } => *len,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    fn slice(&self, offset: u64, len: usize) -> Vec<u8> {
        match self {
            Content::Bytes(b) => b[offset as usize..offset as usize + len].to_vec(),
            Content::Generated { seed, .. } => generated_chunk(*seed, offset, len),
        }
    }
}

impl From<Vec<u8>> for Content {
    fn from(v: Vec<u8>) -> Self {
        Content::Bytes(Arc::new(v))
    }
}

/// Server behavior, changeable while the server runs.
#[derive(Debug, Clone)]
pub struct ServerConfig {
    /// Honor `Range` requests (206). When false, always answers 200 with the full body.
    pub accept_ranges: bool,
    /// Bytes per second per connection; `None` means unthrottled.
    pub rate: Option<u64>,
    /// Apply `rate` only to responses starting at or after this offset
    /// (one slow part of the file, the rest fast).
    pub slow_from: Option<u64>,
    /// `ETag` header value, if any.
    pub etag: Option<String>,
    /// `Last-Modified` header value, if any.
    pub last_modified: Option<String>,
    /// `Content-Disposition` header value, if any.
    pub content_disposition: Option<String>,
    /// Omit `Content-Length` on full (200) responses.
    pub hide_length: bool,
    /// Answer `429 Too Many Requests` when more connections than this are open.
    pub max_connections: Option<u64>,
    /// Link speed shared by all connections, in bytes per second.
    pub global_rate: Option<u64>,
    /// Abruptly close every open connection at this interval (network drop).
    pub drop_every: Option<Duration>,
    /// Stop sending (hang) after this many body bytes in each response.
    pub stall_after: Option<u64>,
    /// Answer `403 Forbidden` for this exact path (e.g. "/old.bin"): an expired link.
    pub forbidden_path: Option<String>,
}

impl Default for ServerConfig {
    fn default() -> Self {
        Self {
            accept_ranges: true,
            rate: None,
            slow_from: None,
            etag: Some("\"v1\"".into()),
            last_modified: Some("Wed, 16 Dec 2026 10:00:00 GMT".into()),
            content_disposition: None,
            hide_length: false,
            max_connections: None,
            global_rate: None,
            drop_every: None,
            stall_after: None,
            forbidden_path: None,
        }
    }
}

struct Shared {
    content: Mutex<Content>,
    config: Mutex<ServerConfig>,
    requests: AtomicU64,
    connections: AtomicU64,
    active: AtomicU64,
    peak: AtomicU64,
    stop: AtomicBool,
    /// Bumped on every forced drop; responses abort when it changes.
    generation: AtomicU64,
    drops: AtomicU64,
    /// Next `fail_next` requests answer `fail_status`.
    fail_left: AtomicU64,
    fail_status: AtomicU64,
    /// Global token bucket: next instant the link is free.
    link_free_at: Mutex<Instant>,
    /// Request heads, most recent last (capped).
    heads: Mutex<Vec<String>>,
}

/// A running test server. Dropping it stops accepting new connections.
pub struct TestServer {
    addr: SocketAddr,
    shared: Arc<Shared>,
}

impl TestServer {
    /// Starts a server on 127.0.0.1 with a random port, serving `content` at any path.
    pub async fn start(content: impl Into<Content>, config: ServerConfig) -> Self {
        Self::start_on(0, content, config).await
    }

    /// Like [`TestServer::start`] on a fixed port (0 = random).
    pub async fn start_on(port: u16, content: impl Into<Content>, config: ServerConfig) -> Self {
        let listener = TcpListener::bind(("127.0.0.1", port)).await.expect("bind");
        let addr = listener.local_addr().expect("addr");
        let shared = Arc::new(Shared {
            content: Mutex::new(content.into()),
            config: Mutex::new(config),
            requests: AtomicU64::new(0),
            connections: AtomicU64::new(0),
            active: AtomicU64::new(0),
            peak: AtomicU64::new(0),
            stop: AtomicBool::new(false),
            generation: AtomicU64::new(0),
            drops: AtomicU64::new(0),
            fail_left: AtomicU64::new(0),
            fail_status: AtomicU64::new(503),
            link_free_at: Mutex::new(Instant::now()),
            heads: Mutex::new(Vec::new()),
        });
        // Forced network drops.
        let s = shared.clone();
        tokio::spawn(async move {
            let mut last = Instant::now();
            while !s.stop.load(Ordering::Relaxed) {
                tokio::time::sleep(Duration::from_millis(20)).await;
                let every = s.config.lock().unwrap().drop_every;
                if let Some(every) = every
                    && last.elapsed() >= every
                {
                    s.generation.fetch_add(1, Ordering::Relaxed);
                    s.drops.fetch_add(1, Ordering::Relaxed);
                    last = Instant::now();
                }
            }
        });
        let s = shared.clone();
        tokio::spawn(async move {
            while !s.stop.load(Ordering::Relaxed) {
                let Ok((stream, _)) = listener.accept().await else {
                    continue;
                };
                s.connections.fetch_add(1, Ordering::Relaxed);
                let now = s.active.fetch_add(1, Ordering::Relaxed) + 1;
                s.peak.fetch_max(now, Ordering::Relaxed);
                let s = s.clone();
                tokio::spawn(async move {
                    let _ = handle(stream, s.clone()).await;
                    s.active.fetch_sub(1, Ordering::Relaxed);
                });
            }
        });
        Self { addr, shared }
    }

    /// Listening port.
    pub fn port(&self) -> u16 {
        self.addr.port()
    }

    /// URL of a file on this server, e.g. `url("file.bin")`.
    pub fn url(&self, path: &str) -> String {
        format!("http://{}/{}", self.addr, path.trim_start_matches('/'))
    }

    /// Replaces the served content.
    pub fn set_content(&self, content: impl Into<Content>) {
        *self.shared.content.lock().unwrap() = content.into();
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

    /// Makes the next `n` requests fail with `status` (and `Retry-After: 1`).
    pub fn fail_next(&self, n: u64, status: u16) {
        self.shared
            .fail_status
            .store(u64::from(status), Ordering::Relaxed);
        self.shared.fail_left.store(n, Ordering::Relaxed);
    }

    /// Raw request heads received so far (request line + headers).
    pub fn request_heads(&self) -> Vec<String> {
        self.shared.heads.lock().unwrap().clone()
    }

    /// Number of forced drops so far.
    pub fn drops(&self) -> u64 {
        self.shared.drops.load(Ordering::Relaxed)
    }

    /// Highest number of simultaneously open TCP connections.
    pub fn peak_connections(&self) -> u64 {
        self.shared.peak.load(Ordering::Relaxed)
    }

    /// Resets the peak connection counter.
    pub fn reset_peak(&self) {
        let now = self.shared.active.load(Ordering::Relaxed);
        self.shared.peak.store(now, Ordering::Relaxed);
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
        {
            let mut heads = shared.heads.lock().unwrap();
            if heads.len() >= 1000 {
                heads.remove(0);
            }
            heads.push(head.clone());
        }
        let content = shared.content.lock().unwrap().clone();
        let config = shared.config.lock().unwrap().clone();
        let path = head.split_whitespace().nth(1).unwrap_or("/").to_string();
        if config.forbidden_path.as_deref() == Some(path.as_str()) {
            stream
                .write_all(b"HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\n\r\n")
                .await?;
            continue;
        }
        if take_one(&shared.fail_left) {
            let status = shared.fail_status.load(Ordering::Relaxed);
            let resp =
                format!("HTTP/1.1 {status} Failure\r\nRetry-After: 1\r\nContent-Length: 0\r\n\r\n");
            stream.write_all(resp.as_bytes()).await?;
            continue;
        }
        if let Some(limit) = config.max_connections
            && shared.active.load(Ordering::Relaxed) > limit
        {
            stream
                .write_all(b"HTTP/1.1 429 Too Many Requests\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
                .await?;
            return Ok(());
        }
        let is_head = head.starts_with("HEAD ");
        let range = header(&head, "range").and_then(|r| parse_range(&r, content.len()));

        let total = content.len();
        let (status, start, end) = match range {
            Some((s, e)) if config.accept_ranges => ("206 Partial Content", s, e),
            _ => ("200 OK", 0, total.saturating_sub(1)),
        };
        let body_len = if total == 0 { 0 } else { end - start + 1 };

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
            resp.push_str(&format!("Content-Length: {body_len}\r\n"));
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
            send_body(&mut stream, &shared, &content, start, body_len, &config).await?;
        }
        stream.flush().await?;
        if close {
            return Ok(());
        }
    }
}

async fn send_body(
    stream: &mut TcpStream,
    shared: &Shared,
    content: &Content,
    start: u64,
    len: u64,
    config: &ServerConfig,
) -> std::io::Result<()> {
    let generation = shared.generation.load(Ordering::Relaxed);
    let dropped = || shared.generation.load(Ordering::Relaxed) != generation;
    let reset = || std::io::Error::new(std::io::ErrorKind::ConnectionReset, "forced drop");
    let rate = config
        .rate
        .filter(|_| config.slow_from.is_none_or(|from| start >= from));
    // Per-connection rate: 10 pieces per second. Global rate: 20 pieces per second.
    let piece = match (rate, config.global_rate) {
        (Some(r), _) => (r / 10).max(1),
        (None, Some(g)) => (g / 20).max(1),
        (None, None) => 256 * 1024,
    };
    let mut sent = 0;
    while sent < len {
        if dropped() {
            return Err(reset());
        }
        if let Some(limit) = config.stall_after
            && sent >= limit
        {
            // Hang until the client gives up (or a forced drop).
            while !dropped() && !shared.stop.load(Ordering::Relaxed) {
                tokio::time::sleep(Duration::from_millis(50)).await;
            }
            return Err(reset());
        }
        let mut n = piece.min(len - sent);
        if let Some(limit) = config.stall_after {
            n = n.min(limit - sent);
        }
        if let Some(g) = config.global_rate {
            let wait_until = {
                let mut free = shared.link_free_at.lock().unwrap();
                let now = Instant::now();
                let begin = (*free).max(now);
                *free = begin + Duration::from_secs_f64(n as f64 / g as f64);
                *free
            };
            tokio::time::sleep_until(wait_until.into()).await;
            if dropped() {
                return Err(reset());
            }
        }
        stream
            .write_all(&content.slice(start + sent, n as usize))
            .await?;
        sent += n;
        if rate.is_some() {
            stream.flush().await?;
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
    }
    Ok(())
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

/// Minimal SOCKS5 proxy (no auth, CONNECT only) that counts tunnels.
pub struct Socks5Proxy {
    addr: SocketAddr,
    tunnels: Arc<AtomicU64>,
}

impl Socks5Proxy {
    pub async fn start() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
        let addr = listener.local_addr().expect("addr");
        let tunnels = Arc::new(AtomicU64::new(0));
        let t = tunnels.clone();
        tokio::spawn(async move {
            while let Ok((stream, _)) = listener.accept().await {
                let t = t.clone();
                tokio::spawn(async move {
                    let _ = socks5_tunnel(stream, t).await;
                });
            }
        });
        Self { addr, tunnels }
    }

    /// Proxy URL, e.g. `socks5://127.0.0.1:1080`.
    pub fn url(&self) -> String {
        format!("socks5://{}", self.addr)
    }

    /// Tunnels opened so far.
    pub fn tunnels(&self) -> u64 {
        self.tunnels.load(Ordering::Relaxed)
    }
}

async fn socks5_tunnel(mut client: TcpStream, tunnels: Arc<AtomicU64>) -> std::io::Result<()> {
    let mut head = [0u8; 2];
    client.read_exact(&mut head).await?;
    let mut methods = vec![0u8; head[1] as usize];
    client.read_exact(&mut methods).await?;
    client.write_all(&[5, 0]).await?; // no authentication
    let mut req = [0u8; 4];
    client.read_exact(&mut req).await?;
    let host = match req[3] {
        1 => {
            let mut ip = [0u8; 4];
            client.read_exact(&mut ip).await?;
            std::net::Ipv4Addr::from(ip).to_string()
        }
        3 => {
            let mut len = [0u8; 1];
            client.read_exact(&mut len).await?;
            let mut name = vec![0u8; len[0] as usize];
            client.read_exact(&mut name).await?;
            String::from_utf8_lossy(&name).into_owned()
        }
        4 => {
            let mut ip = [0u8; 16];
            client.read_exact(&mut ip).await?;
            format!("[{}]", std::net::Ipv6Addr::from(ip))
        }
        _ => return Ok(()),
    };
    let mut port = [0u8; 2];
    client.read_exact(&mut port).await?;
    let port = u16::from_be_bytes(port);
    let mut upstream = TcpStream::connect(format!("{host}:{port}")).await?;
    client.write_all(&[5, 0, 0, 1, 0, 0, 0, 0, 0, 0]).await?;
    tunnels.fetch_add(1, Ordering::Relaxed);
    tokio::io::copy_bidirectional(&mut client, &mut upstream).await?;
    Ok(())
}

/// Decrements `counter` if it is positive (MSRV-friendly `try_update`).
fn take_one(counter: &AtomicU64) -> bool {
    let mut cur = counter.load(Ordering::Relaxed);
    while cur > 0 {
        match counter.compare_exchange(cur, cur - 1, Ordering::Relaxed, Ordering::Relaxed) {
            Ok(_) => return true,
            Err(actual) => cur = actual,
        }
    }
    false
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
    fn generated_chunks_are_position_based() {
        let whole = generated_chunk(9, 0, 100);
        assert_eq!(generated_chunk(9, 13, 50), whole[13..63].to_vec());
        assert_ne!(generated_chunk(10, 0, 100), whole);
    }

    #[test]
    fn parses_ranges() {
        assert_eq!(parse_range("bytes=0-0", 10), Some((0, 0)));
        assert_eq!(parse_range("bytes=5-", 10), Some((5, 9)));
        assert_eq!(parse_range("bytes=5-100", 10), Some((5, 9)));
        assert_eq!(parse_range("bytes=10-", 10), None);
    }
}
