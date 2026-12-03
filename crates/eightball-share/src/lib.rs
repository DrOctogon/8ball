//! Read-only LAN sharing of one model file (e13): a sharer serves the saved file over plain HTTP
//! to followers that present a 6-digit pairing code; followers long-poll for saved changes.
//!
//! Security limits: no write endpoint; listens only on a private, link-local or (explicitly
//! chosen) loopback address and drops peers outside those ranges; the pairing code is the only
//! guard and traffic is not encrypted; 10 wrong codes lock the share until it is restarted.
//! Encrypted (`.age`) models are refused because sharing would send their plaintext.

use std::fmt;
use std::io::{self, Read, Write};
use std::net::{IpAddr, Shutdown, SocketAddr, TcpListener, TcpStream, ToSocketAddrs, UdpSocket};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::time::{Duration, Instant, SystemTime};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

pub const DEFAULT_PORT: u16 = 4889;
/// Largest model file served.
const MAX_FILE: u64 = 8 << 20;
const MAX_HEAD: usize = 8 << 10;
/// Wrong pairing codes (from anyone) before the share locks.
pub const MAX_FAILURES: u32 = 10;
const MAX_CONNECTIONS: usize = 64;
const LONG_POLL: Duration = Duration::from_secs(25);
const WATCH_EVERY: Duration = Duration::from_millis(300);

/// The shared file as served by `GET /v1/model`; `version` counts changes since sharing began.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Snapshot {
    pub text: String,
    pub sha256: String,
    pub version: u64,
}

/// Private (RFC 1918), link-local, IPv6 unique-local or loopback.
pub fn lan_address(ip: IpAddr) -> bool {
    match ip.to_canonical() {
        IpAddr::V4(v4) => v4.is_private() || v4.is_link_local() || v4.is_loopback(),
        IpAddr::V6(v6) => {
            let s = v6.segments()[0];
            v6.is_loopback() || s & 0xfe00 == 0xfc00 || s & 0xffc0 == 0xfe80
        }
    }
}

/// The address of the interface that routes off this machine, if it is a private LAN address.
pub fn primary_lan_address() -> Option<IpAddr> {
    let s = UdpSocket::bind("0.0.0.0:0").ok()?;
    // TEST-NET-1: connecting a UDP socket only picks the route; nothing is sent.
    s.connect("192.0.2.1:9").ok()?;
    let ip = s.local_addr().ok()?.ip();
    (lan_address(ip) && !ip.is_loopback()).then_some(ip)
}

struct State {
    path: PathBuf,
    code: String,
    snapshot: Mutex<Snapshot>,
    changed: Condvar,
    failures: AtomicU32,
    connections: AtomicUsize,
    stop: AtomicBool,
}

/// A running share; dropping it stops listening.
pub struct Share {
    pub code: String,
    pub url: String,
    addr: SocketAddr,
    state: Arc<State>,
}

impl Share {
    /// Serve `path` on `bind` (default: the primary private LAN address) and `port` (0: any).
    pub fn start(path: &Path, bind: Option<IpAddr>, port: u16) -> Result<Share, String> {
        if path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("age"))
        {
            return Err(encrypted_refusal(path));
        }
        let ip = bind
            .or_else(primary_lan_address)
            .ok_or("no private LAN address found; choose one with --bind")?;
        if !lan_address(ip) {
            return Err(format!(
                "refusing to share on {ip}: only private, link-local or loopback addresses are allowed"
            ));
        }
        let text = read_model(path)?;
        let listener = TcpListener::bind(SocketAddr::new(ip, port))
            .map_err(|e| format!("cannot listen on {ip}:{port}: {e}"))?;
        let addr = listener.local_addr().map_err(|e| e.to_string())?;
        let mut n = [0u8; 4];
        getrandom::fill(&mut n).map_err(|_| "no OS random source for the pairing code")?;
        let code = format!("{:06}", u32::from_le_bytes(n) % 1_000_000);
        let state = Arc::new(State {
            path: path.to_path_buf(),
            code: code.clone(),
            snapshot: Mutex::new(Snapshot {
                sha256: sha256(&text),
                text,
                version: 1,
            }),
            changed: Condvar::new(),
            failures: AtomicU32::new(0),
            connections: AtomicUsize::new(0),
            stop: AtomicBool::new(false),
        });
        let watcher = state.clone();
        std::thread::spawn(move || watch(&watcher));
        let acceptor = state.clone();
        std::thread::spawn(move || accept(&listener, &acceptor));
        Ok(Share {
            code,
            url: format!("http://{addr}"),
            addr,
            state,
        })
    }

    /// True once too many wrong codes were tried.
    pub fn locked(&self) -> bool {
        self.state.failures.load(Ordering::Relaxed) >= MAX_FAILURES
    }

    pub fn path(&self) -> &Path {
        &self.state.path
    }
}

impl Drop for Share {
    fn drop(&mut self) {
        self.state.stop.store(true, Ordering::Relaxed);
        self.state.changed.notify_all();
        // Wake the blocking accept so its thread sees the stop flag and closes the socket.
        let _ = TcpStream::connect_timeout(&self.addr, Duration::from_secs(1));
    }
}

fn encrypted_refusal(path: &Path) -> String {
    format!(
        "refusing to share encrypted model {}: followers would receive its plaintext unencrypted over the network",
        path.display()
    )
}

fn sha256(text: &str) -> String {
    hex::encode(Sha256::digest(text.as_bytes()))
}

fn read_model(path: &Path) -> Result<String, String> {
    let len = std::fs::metadata(path)
        .map_err(|e| format!("cannot read {}: {e}", path.display()))?
        .len();
    if len > MAX_FILE {
        return Err(format!("{} is over 8 MiB", path.display()));
    }
    let text = std::fs::read_to_string(path)
        .map_err(|e| format!("cannot read {}: {e}", path.display()))?;
    if text.starts_with("age-encryption.org/") {
        return Err(encrypted_refusal(path));
    }
    Ok(text)
}

fn stamp(path: &Path) -> Option<(SystemTime, u64)> {
    let m = std::fs::metadata(path).ok()?;
    Some((m.modified().ok()?, m.len()))
}

/// Poll the file's mtime and size; on a change publish a new version if the content differs.
fn watch(state: &State) {
    let mut last = stamp(&state.path);
    while !state.stop.load(Ordering::Relaxed) {
        std::thread::sleep(WATCH_EVERY);
        let now = stamp(&state.path);
        if now.is_none() || now == last {
            continue;
        }
        // Mid-save (missing, partial or unreadable) files are retried on the next tick.
        let Ok(text) = read_model(&state.path) else {
            continue;
        };
        last = now;
        let hash = sha256(&text);
        let mut snap = state
            .snapshot
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if snap.sha256 != hash {
            *snap = Snapshot {
                text,
                sha256: hash,
                version: snap.version + 1,
            };
            state.changed.notify_all();
        }
    }
}

fn accept(listener: &TcpListener, state: &Arc<State>) {
    for stream in listener.incoming() {
        if state.stop.load(Ordering::Relaxed) {
            return;
        }
        let Ok(stream) = stream else { continue };
        let peer_ok = stream.peer_addr().is_ok_and(|a| lan_address(a.ip()));
        if !peer_ok || state.connections.fetch_add(1, Ordering::Relaxed) >= MAX_CONNECTIONS {
            if peer_ok {
                state.connections.fetch_sub(1, Ordering::Relaxed);
            }
            let _ = stream.shutdown(Shutdown::Both);
            continue;
        }
        let state = state.clone();
        std::thread::spawn(move || {
            let _ = handle(stream, &state);
            state.connections.fetch_sub(1, Ordering::Relaxed);
        });
    }
}

fn handle(mut s: TcpStream, state: &State) -> io::Result<()> {
    s.set_read_timeout(Some(Duration::from_secs(10)))?;
    s.set_write_timeout(Some(Duration::from_secs(30)))?;
    let (status, body) = respond(&mut s, state);
    let reason = match status {
        200 => "OK",
        304 => "Not Modified",
        400 => "Bad Request",
        401 => "Unauthorized",
        404 => "Not Found",
        405 => "Method Not Allowed",
        423 => "Locked",
        _ => "Error",
    };
    write!(
        s,
        "HTTP/1.1 {status} {reason}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\nCache-Control: no-store\r\n\r\n",
        body.len()
    )?;
    s.write_all(body.as_bytes())?;
    s.flush()
}

fn error(status: u16, msg: &str) -> (u16, String) {
    (status, serde_json::json!({ "error": msg }).to_string())
}

fn respond(s: &mut TcpStream, state: &State) -> (u16, String) {
    let mut buf = Vec::new();
    let mut chunk = [0u8; 2048];
    loop {
        let n = match s.read(&mut chunk) {
            Ok(0) | Err(_) => return error(400, "incomplete request"),
            Ok(n) => n,
        };
        buf.extend_from_slice(&chunk[..n]);
        let mut headers = [httparse::EMPTY_HEADER; 32];
        let mut req = httparse::Request::new(&mut headers);
        match req.parse(&buf) {
            Ok(httparse::Status::Partial) if buf.len() <= MAX_HEAD => continue,
            Ok(httparse::Status::Partial) | Err(_) => return error(400, "malformed request"),
            Ok(httparse::Status::Complete(_)) => {}
        }
        let (path, query) = req
            .path
            .unwrap_or_default()
            .split_once('?')
            .unwrap_or((req.path.unwrap_or_default(), ""));
        if path != "/v1/model" {
            return error(404, "not found (GET /v1/model)");
        }
        if req.method != Some("GET") {
            return error(405, "read-only: only GET /v1/model");
        }
        if state.failures.load(Ordering::Relaxed) >= MAX_FAILURES {
            return error(
                423,
                "too many wrong pairing codes: sharing is locked; the sharer must share again",
            );
        }
        let expected = format!("Bearer {}", state.code);
        let authorized = req.headers.iter().any(|h| {
            h.name.eq_ignore_ascii_case("authorization")
                && constant_time_eq(h.value, expected.as_bytes())
        });
        if !authorized {
            state.failures.fetch_add(1, Ordering::Relaxed);
            return error(401, "missing or wrong pairing code");
        }
        let since = query
            .split('&')
            .find_map(|kv| kv.strip_prefix("since="))
            .map(str::parse::<u64>);
        let since = match since {
            Some(Err(_)) => return error(400, "since must be a version number"),
            Some(Ok(v)) => Some(v),
            None => None,
        };
        let deadline = Instant::now() + LONG_POLL;
        let mut snap = state
            .snapshot
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        while since == Some(snap.version) {
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() || state.stop.load(Ordering::Relaxed) {
                return (304, String::new());
            }
            snap = state
                .changed
                .wait_timeout(snap, left)
                .unwrap_or_else(PoisonError::into_inner)
                .0;
        }
        return (200, serde_json::to_string(&*snap).unwrap_or_default());
    }
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

/// Why a fetch failed: `Rejected` (wrong code, locked share) will not succeed by retrying.
#[derive(Debug)]
pub enum FetchError {
    Rejected(String),
    Failed(String),
}

impl fmt::Display for FetchError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            FetchError::Rejected(m) | FetchError::Failed(m) => f.write_str(m),
        }
    }
}

/// `host:port` of an `http://host:port[/…]` share URL whose host resolves to a LAN address.
fn share_addr(url: &str) -> Result<(String, SocketAddr), FetchError> {
    let bad = |m: String| FetchError::Rejected(m);
    let rest = url.trim().strip_prefix("http://").ok_or_else(|| {
        bad(format!(
            "'{url}': share URLs look like http://192.168.1.20:4889"
        ))
    })?;
    let host = rest.split('/').next().unwrap_or_default();
    let addrs: Vec<SocketAddr> = host
        .to_socket_addrs()
        .map_err(|e| bad(format!("'{url}': {e} (include the port)")))?
        .collect();
    let addr = addrs
        .iter()
        .find(|a| lan_address(a.ip()))
        .ok_or_else(|| bad(format!("refusing {host}: not a private LAN address")))?;
    Ok((host.to_string(), *addr))
}

/// `GET /v1/model` from a share. With `since`, waits up to ~25 s for a newer version and returns
/// `None` if there is none yet.
pub fn fetch(url: &str, code: &str, since: Option<u64>) -> Result<Option<Snapshot>, FetchError> {
    let (host, addr) = share_addr(url)?;
    let failed = |e: io::Error| FetchError::Failed(format!("{url}: {e}"));
    let mut s = TcpStream::connect_timeout(&addr, Duration::from_secs(5)).map_err(failed)?;
    let wait = if since.is_some() {
        LONG_POLL + Duration::from_secs(10)
    } else {
        Duration::from_secs(15)
    };
    s.set_read_timeout(Some(wait)).map_err(failed)?;
    let query = since.map(|v| format!("?since={v}")).unwrap_or_default();
    write!(
        s,
        "GET /v1/model{query} HTTP/1.1\r\nHost: {host}\r\nAuthorization: Bearer {}\r\nConnection: close\r\n\r\n",
        code.trim()
    )
    .map_err(failed)?;
    let mut buf = Vec::new();
    s.take(2 * MAX_FILE + MAX_HEAD as u64)
        .read_to_end(&mut buf)
        .map_err(failed)?;
    let mut headers = [httparse::EMPTY_HEADER; 32];
    let mut resp = httparse::Response::new(&mut headers);
    let head = match resp.parse(&buf) {
        Ok(httparse::Status::Complete(n)) => n,
        _ => return Err(FetchError::Failed(format!("{url}: malformed response"))),
    };
    let body = &buf[head..];
    let message = || {
        serde_json::from_slice::<serde_json::Value>(body)
            .ok()
            .and_then(|v| v["error"].as_str().map(str::to_string))
            .unwrap_or_else(|| format!("HTTP {}", resp.code.unwrap_or_default()))
    };
    match resp.code {
        Some(200) => serde_json::from_slice(body)
            .map(Some)
            .map_err(|e| FetchError::Failed(format!("{url}: bad response: {e}"))),
        Some(304) => Ok(None),
        Some(401 | 404 | 423) => Err(FetchError::Rejected(message())),
        _ => Err(FetchError::Failed(message())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lan_address_allows_only_local_ranges() {
        for ok in [
            "10.1.2.3",
            "172.16.0.1",
            "192.168.1.5",
            "169.254.3.4",
            "127.0.0.1",
            "::1",
            "fd00::1",
            "fe80::1",
        ] {
            assert!(lan_address(ok.parse().unwrap()), "{ok}");
        }
        for bad in [
            "8.8.8.8",
            "172.32.0.1",
            "0.0.0.0",
            "2001:db8::1",
            "::ffff:8.8.8.8",
        ] {
            assert!(!lan_address(bad.parse().unwrap()), "{bad}");
        }
    }

    #[test]
    fn share_addr_requires_http_and_a_lan_host() {
        assert!(share_addr("http://127.0.0.1:4889/").is_ok());
        assert!(share_addr("https://127.0.0.1:4889").is_err());
        assert!(share_addr("http://8.8.8.8:4889").is_err());
        assert!(share_addr("http://127.0.0.1").is_err());
    }

    #[test]
    fn share_refuses_public_bind_and_age_files() {
        let dir = std::env::temp_dir().join(format!("8ball-share-unit-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let plain = dir.join("m.yaml");
        std::fs::write(&plain, "schema: 8ball/v0\n").unwrap();
        let e = Share::start(&plain, Some("8.8.8.8".parse().unwrap()), 0)
            .err()
            .unwrap();
        assert!(e.contains("only private"), "{e}");
        let e = Share::start(
            &dir.join("m.yaml.age"),
            Some("127.0.0.1".parse().unwrap()),
            0,
        )
        .err()
        .unwrap();
        assert!(e.contains("encrypted"), "{e}");
        let disguised = dir.join("m2.yaml");
        std::fs::write(&disguised, "age-encryption.org/v1\n...").unwrap();
        let e = Share::start(&disguised, Some("127.0.0.1".parse().unwrap()), 0)
            .err()
            .unwrap();
        assert!(e.contains("encrypted"), "{e}");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
