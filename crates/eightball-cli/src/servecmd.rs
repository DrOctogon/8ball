//! `8ball serve`: the MCP tool set as JSON over HTTP(S) on loopback, plus the Excel add-in's
//! task pane, so page and API share one origin.
//!
//! Security: binds loopback only; every tool call needs the per-session bearer token printed at
//! start; cross-origin browser requests are refused unless their origin is allowed explicitly.

use std::io::{self, Read, Write};
use std::net::{IpAddr, SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;
use std::time::Duration;

use rustls::pki_types::{CertificateDer, PrivateKeyDer, pem::PemObject};
use serde_json::{Value, json};

/// Largest accepted request body (a model with inline data).
const MAX_BODY: usize = 8 << 20;
const MAX_HEAD: usize = 64 << 10;

const TASKPANE_HTML: &str = include_str!("../../../integrations/excel/taskpane.html");
const TASKPANE_JS: &str = include_str!("../../../integrations/excel/taskpane.js");
const ICON_32: &[u8] = include_bytes!("../../../apps/desktop/src-tauri/icons/32x32.png");
const ICON_80: &[u8] = include_bytes!("../../../apps/desktop/src-tauri/icons/128x128.png");

#[derive(clap::Args)]
pub struct Args {
    /// TCP port (0 picks a free one). The add-in manifest expects 4888.
    #[arg(long, default_value_t = 4888)]
    port: u16,
    /// Loopback address to bind; anything else is refused.
    #[arg(long, default_value = "127.0.0.1")]
    bind: IpAddr,
    /// Extra browser origin allowed to call the API, e.g. https://localhost:3000 (repeatable).
    #[arg(long = "allow-origin")]
    allow_origins: Vec<String>,
    /// TLS certificate (PEM). Default: ~/.office-addin-dev-certs/localhost.crt when present.
    #[arg(long, requires = "tls_key", conflicts_with = "http")]
    tls_cert: Option<PathBuf>,
    /// TLS private key (PEM).
    #[arg(long, requires = "tls_cert", conflicts_with = "http")]
    tls_key: Option<PathBuf>,
    /// Serve plain HTTP even when the Office dev certificate exists.
    #[arg(long)]
    http: bool,
}

struct Server {
    token: String,
    origins: Vec<String>,
    tls: Option<Arc<rustls::ServerConfig>>,
}

pub fn cmd(args: Args) -> ExitCode {
    match run(args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("serve: {e}");
            ExitCode::from(2)
        }
    }
}

fn run(args: Args) -> Result<(), String> {
    if !args.bind.is_loopback() {
        return Err(format!(
            "refusing to listen on {}: only loopback addresses (127.0.0.1, ::1) are allowed",
            args.bind
        ));
    }
    if let Some(o) = args
        .allow_origins
        .iter()
        .find(|o| !(o.starts_with("https://") || o.starts_with("http://")))
    {
        return Err(format!(
            "--allow-origin '{o}': give a full origin like https://localhost:3000"
        ));
    }
    let tls_files = match (args.tls_cert, args.tls_key) {
        (Some(c), Some(k)) => Some((c, k)),
        _ if args.http => None,
        _ => office_dev_cert(),
    };
    let tls = tls_files
        .map(|(c, k)| tls_config(&c, &k).map(Arc::new))
        .transpose()?;
    let listener = TcpListener::bind(SocketAddr::new(args.bind, args.port))
        .map_err(|e| format!("cannot listen on {}:{}: {e}", args.bind, args.port))?;
    let port = listener.local_addr().map_err(|e| e.to_string())?.port();
    let scheme = if tls.is_some() { "https" } else { "http" };
    let mut origins = vec![
        format!("{scheme}://localhost:{port}"),
        format!("{scheme}://127.0.0.1:{port}"),
    ];
    origins.extend(args.allow_origins);
    let server = Arc::new(Server {
        token: new_token()?,
        origins,
        tls,
    });
    println!("url: {scheme}://localhost:{port}/taskpane.html");
    println!("token: {}", server.token);
    if server.tls.is_none() && !args.http {
        eprintln!(
            "no TLS certificate (run `npx office-addin-dev-certs install` once): serving plain HTTP, which Excel will not load"
        );
    }
    eprintln!("8ball engine listening on {scheme}://localhost:{port} (Ctrl-C to stop)");
    for stream in listener.incoming().flatten() {
        let server = server.clone();
        std::thread::spawn(move || {
            let _ = server.connection(stream);
        });
    }
    Ok(())
}

/// Microsoft's `npx office-addin-dev-certs install` writes a localhost certificate it has made
/// trusted by the OS; Office's web views reject untrusted ones.
fn office_dev_cert() -> Option<(PathBuf, PathBuf)> {
    let home = std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" })?;
    let dir = Path::new(&home).join(".office-addin-dev-certs");
    let (c, k) = (dir.join("localhost.crt"), dir.join("localhost.key"));
    (c.is_file() && k.is_file()).then_some((c, k))
}

fn tls_config(cert: &Path, key: &Path) -> Result<rustls::ServerConfig, String> {
    let certs = CertificateDer::pem_file_iter(cert)
        .and_then(Iterator::collect::<Result<Vec<_>, _>>)
        .map_err(|e| format!("cannot read certificate {}: {e}", cert.display()))?;
    if certs.is_empty() {
        return Err(format!("no certificate in {}", cert.display()));
    }
    let key = PrivateKeyDer::from_pem_file(key)
        .map_err(|e| format!("cannot read private key {}: {e}", key.display()))?;
    rustls::ServerConfig::builder_with_provider(Arc::new(rustls::crypto::ring::default_provider()))
        .with_safe_default_protocol_versions()
        .and_then(|b| b.with_no_client_auth().with_single_cert(certs, key))
        .map_err(|e| format!("TLS setup: {e}"))
}

fn new_token() -> Result<String, String> {
    let mut bytes = [0u8; 32];
    rustls::crypto::ring::default_provider()
        .secure_random
        .fill(&mut bytes)
        .map_err(|_| "no OS random source for the session token")?;
    Ok(bytes.iter().map(|b| format!("{b:02x}")).collect())
}

struct Request {
    method: String,
    path: String,
    origin: Option<String>,
    host: Option<String>,
    authorization: Option<String>,
    body: Vec<u8>,
}

struct Response {
    status: u16,
    content_type: &'static str,
    body: Vec<u8>,
    preflight: bool,
}

fn json_response(status: u16, v: &Value) -> Response {
    Response {
        status,
        content_type: "application/json",
        body: v.to_string().into_bytes(),
        preflight: false,
    }
}

fn error(status: u16, msg: &str) -> Response {
    json_response(status, &json!({ "error": msg }))
}

impl Server {
    fn connection(&self, mut tcp: TcpStream) -> io::Result<()> {
        tcp.set_read_timeout(Some(Duration::from_secs(30)))?;
        tcp.set_write_timeout(Some(Duration::from_secs(30)))?;
        match &self.tls {
            None => self.exchange(&mut tcp),
            Some(cfg) => {
                let conn = rustls::ServerConnection::new(cfg.clone()).map_err(io::Error::other)?;
                let mut s = rustls::StreamOwned::new(conn, tcp);
                self.exchange(&mut s)?;
                s.conn.send_close_notify();
                s.flush()
            }
        }
    }

    /// One request per connection (`Connection: close`).
    fn exchange(&self, s: &mut (impl Read + Write)) -> io::Result<()> {
        let (resp, origin) = match read_request(s) {
            Ok(req) => {
                let origin = req.origin.clone().filter(|o| self.origins.contains(o));
                (self.route(&req), origin)
            }
            Err(resp) => (resp, None),
        };
        write_response(s, &resp, origin.as_deref())
    }

    fn route(&self, req: &Request) -> Response {
        // DNS rebinding: a page on another site can resolve its own name to 127.0.0.1, but its
        // requests still carry that name in Host.
        if !req.host.as_deref().is_some_and(loopback_host) {
            return error(403, "host not allowed (use localhost or 127.0.0.1)");
        }
        let origin_ok = req.origin.as_ref().is_none_or(|o| self.origins.contains(o));
        if !origin_ok {
            return error(403, "origin not allowed (see `8ball serve --allow-origin`)");
        }
        if req.method == "OPTIONS" && req.origin.is_some() {
            return Response {
                status: 204,
                content_type: "text/plain",
                body: vec![],
                preflight: true,
            };
        }
        let file = |content_type, body: &[u8]| Response {
            status: 200,
            content_type,
            body: body.to_vec(),
            preflight: false,
        };
        match (req.method.as_str(), req.path.as_str()) {
            ("GET", "/" | "/taskpane.html") => {
                return file("text/html; charset=utf-8", TASKPANE_HTML.as_bytes());
            }
            ("GET", "/taskpane.js") => {
                return file("text/javascript; charset=utf-8", TASKPANE_JS.as_bytes());
            }
            ("GET", "/icon-32.png") => return file("image/png", ICON_32),
            ("GET", "/icon-80.png") => return file("image/png", ICON_80),
            _ => {}
        }
        let Some(tool) = req.path.strip_prefix("/v1/tools/") else {
            return error(404, "not found");
        };
        if req.method != "POST" {
            return error(404, "tools are called with POST");
        }
        let expected = format!("Bearer {}", self.token);
        if !req
            .authorization
            .as_deref()
            .is_some_and(|a| constant_time_eq(a.as_bytes(), expected.as_bytes()))
        {
            return error(
                401,
                "missing or wrong token (Authorization: Bearer <token>)",
            );
        }
        if !eightball_mcp::tools().iter().any(|t| t["name"] == tool) {
            return error(404, &format!("unknown tool '{tool}'"));
        }
        let args: Value = if req.body.iter().all(u8::is_ascii_whitespace) {
            json!({})
        } else {
            match serde_json::from_slice(&req.body) {
                Ok(v @ Value::Object(_)) => v,
                _ => return error(400, "body must be a JSON object of tool arguments"),
            }
        };
        match eightball_mcp::call(tool, &args) {
            Ok(v) => json_response(200, &v),
            Err(e) => error(422, &e),
        }
    }
}

/// `localhost`, `127.0.0.1` or `[::1]`, with or without a port.
fn loopback_host(h: &str) -> bool {
    let name = if let Some(rest) = h.strip_prefix('[') {
        rest.split(']').next().unwrap_or("")
    } else {
        h.rsplit_once(':').map_or(h, |(n, _)| n)
    };
    matches!(
        name.to_ascii_lowercase().as_str(),
        "localhost" | "127.0.0.1" | "::1"
    )
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

fn read_request(s: &mut impl Read) -> Result<Request, Response> {
    let bad = |m: &str| error(400, m);
    let mut buf = Vec::with_capacity(4096);
    let mut chunk = [0u8; 8192];
    loop {
        let n = s.read(&mut chunk).map_err(|_| bad("read error"))?;
        if n == 0 {
            return Err(bad("incomplete request"));
        }
        buf.extend_from_slice(&chunk[..n]);
        let mut headers = [httparse::EMPTY_HEADER; 64];
        let mut parsed = httparse::Request::new(&mut headers);
        match parsed.parse(&buf) {
            Ok(httparse::Status::Partial) if buf.len() <= MAX_HEAD => continue,
            Ok(httparse::Status::Partial) => return Err(error(431, "headers too large")),
            Err(_) => return Err(bad("malformed request")),
            Ok(httparse::Status::Complete(head)) => {
                let header = |name: &str| {
                    parsed
                        .headers
                        .iter()
                        .find(|h| h.name.eq_ignore_ascii_case(name))
                        .and_then(|h| std::str::from_utf8(h.value).ok())
                        .map(str::to_string)
                };
                if header("transfer-encoding").is_some() {
                    return Err(error(411, "send a Content-Length body"));
                }
                let len: usize = match header("content-length") {
                    None => 0,
                    Some(v) => v.trim().parse().map_err(|_| bad("bad Content-Length"))?,
                };
                if len > MAX_BODY {
                    return Err(error(413, "request body over 8 MiB"));
                }
                let mut req = Request {
                    method: parsed.method.unwrap_or_default().to_string(),
                    path: parsed.path.unwrap_or_default().to_string(),
                    origin: header("origin"),
                    host: header("host"),
                    authorization: header("authorization"),
                    body: buf[head..].to_vec(),
                };
                if req.body.len() < len {
                    let mut rest = vec![0u8; len - req.body.len()];
                    s.read_exact(&mut rest)
                        .map_err(|_| bad("incomplete body"))?;
                    req.body.extend(rest);
                }
                req.body.truncate(len);
                return Ok(req);
            }
        }
    }
}

fn write_response(s: &mut impl Write, r: &Response, origin: Option<&str>) -> io::Result<()> {
    let reason = match r.status {
        200 => "OK",
        204 => "No Content",
        400 => "Bad Request",
        401 => "Unauthorized",
        403 => "Forbidden",
        404 => "Not Found",
        411 => "Length Required",
        413 => "Payload Too Large",
        422 => "Unprocessable Content",
        431 => "Request Header Fields Too Large",
        _ => "Error",
    };
    let mut head = format!(
        "HTTP/1.1 {} {reason}\r\nContent-Type: {}\r\nContent-Length: {}\r\nConnection: close\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\n",
        r.status,
        r.content_type,
        r.body.len()
    );
    if let Some(o) = origin {
        head.push_str(&format!(
            "Access-Control-Allow-Origin: {o}\r\nVary: Origin\r\n"
        ));
        if r.preflight {
            head.push_str("Access-Control-Allow-Methods: POST\r\nAccess-Control-Allow-Headers: Authorization, Content-Type\r\nAccess-Control-Max-Age: 600\r\n");
        }
    }
    head.push_str("\r\n");
    s.write_all(head.as_bytes())?;
    s.write_all(&r.body)?;
    s.flush()
}
