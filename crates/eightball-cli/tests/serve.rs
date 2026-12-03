//! `8ball serve`: loopback-only HTTP(S) endpoint over the MCP tool set (Excel add-in, e12s01).

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::Arc;

use serde_json::{Value, json};

struct Serve {
    child: Child,
    port: u16,
    token: String,
}

impl Drop for Serve {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn serve(extra: &[&str]) -> Serve {
    let mut child = Command::new(env!("CARGO_BIN_EXE_8ball"))
        .args(["serve", "--port", "0"])
        .args(extra)
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let mut out = BufReader::new(child.stdout.take().unwrap());
    let mut line = |prefix: &str| {
        let mut l = String::new();
        out.read_line(&mut l).unwrap();
        l.trim().strip_prefix(prefix).unwrap().to_string()
    };
    let url = line("url: ");
    let token = line("token: ");
    let port = url.rsplit_once(':').unwrap().1.split('/').next().unwrap();
    Serve {
        port: port.parse().unwrap(),
        token,
        child,
    }
}

/// Raw HTTP/1.1 exchange over any stream: (status, lower-cased head, body).
fn exchange(
    mut s: impl Read + Write,
    method: &str,
    path: &str,
    headers: &[(&str, &str)],
    body: &str,
) -> (u16, String, String) {
    let mut req = format!(
        "{method} {path} HTTP/1.1\r\nHost: localhost\r\nContent-Length: {}\r\n",
        body.len()
    );
    for (k, v) in headers {
        req.push_str(&format!("{k}: {v}\r\n"));
    }
    req.push_str("\r\n");
    req.push_str(body);
    s.write_all(req.as_bytes()).unwrap();
    let mut resp = Vec::new();
    let _ = s.read_to_end(&mut resp);
    let resp = String::from_utf8_lossy(&resp).to_string();
    let (head, body) = resp.split_once("\r\n\r\n").unwrap();
    let status = head.split(' ').nth(1).unwrap().parse().unwrap();
    (status, head.to_ascii_lowercase(), body.to_string())
}

impl Serve {
    fn request(
        &self,
        method: &str,
        path: &str,
        headers: &[(&str, &str)],
        body: &str,
    ) -> (u16, String, String) {
        let s = TcpStream::connect(("127.0.0.1", self.port)).unwrap();
        exchange(s, method, path, headers, body)
    }

    fn tool(&self, name: &str, args: &Value) -> (u16, Value) {
        let auth = format!("Bearer {}", self.token);
        let (status, _, body) = self.request(
            "POST",
            &format!("/v1/tools/{name}"),
            &[("Authorization", &auth)],
            &args.to_string(),
        );
        (status, serde_json::from_str(&body).unwrap())
    }
}

fn futura() -> String {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../templates/futura-apartments.8ball.yaml")
        .display()
        .to_string()
}

#[test]
fn serve_refuses_non_loopback_addresses() {
    for addr in ["0.0.0.0", "192.168.1.10", "::"] {
        let out = Command::new(env!("CARGO_BIN_EXE_8ball"))
            .args(["serve", "--http", "--port", "0", "--bind", addr])
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(2), "{addr}");
        assert!(String::from_utf8_lossy(&out.stderr).contains("loopback"));
    }
}

#[test]
fn serve_runs_futura_apartments_with_sheet_inputs() {
    let s = serve(&["--http"]);
    assert_eq!(s.token.len(), 64);
    let (status, base) = s.tool("run_simulation", &json!({ "path": futura(), "seed": 7 }));
    assert_eq!(status, 200, "{base}");
    let profit = &base["outputs"][0];
    assert_eq!(profit["name"], "profit");
    let mean = profit["summary"]["mean"].as_f64().unwrap();
    // 35 units × $500 − $15,000.
    assert!((mean - 2500.0).abs() < 300.0, "{mean}");
    // Cell values override the model's inputs for the run: $600 rent adds 35 × $100.
    let (status, more) = s.tool(
        "run_simulation",
        &json!({ "path": futura(), "seed": 7, "inputs": { "rent_per_unit": 600 } }),
    );
    assert_eq!(status, 200);
    let more_mean = more["outputs"][0]["summary"]["mean"].as_f64().unwrap();
    assert!((more_mean - mean - 3500.0).abs() < 300.0, "{more_mean}");
    let (status, err) = s.tool(
        "run_simulation",
        &json!({ "path": futura(), "inputs": { "nope": 1 } }),
    );
    assert_eq!(status, 422);
    assert!(err["error"].as_str().unwrap().contains("unknown input"));
}

#[test]
fn serve_requires_the_token_post_and_known_tools() {
    let s = serve(&["--http"]);
    let path = "/v1/tools/list_templates";
    assert_eq!(s.request("POST", path, &[], "{}").0, 401);
    let wrong = [("Authorization", "Bearer 0000")];
    assert_eq!(s.request("POST", path, &wrong, "{}").0, 401);
    let auth = format!("Bearer {}", s.token);
    let ok = [("Authorization", auth.as_str())];
    assert_eq!(s.request("POST", path, &ok, "").0, 200);
    assert_eq!(s.request("GET", path, &ok, "").0, 404);
    assert_eq!(s.request("POST", "/v1/tools/rm_rf", &ok, "{}").0, 404);
    assert_eq!(s.request("POST", "/elsewhere", &ok, "{}").0, 404);
    assert_eq!(s.request("POST", path, &ok, "[1]").0, 400);
    // The add-in page itself is public, and same-origin.
    let (status, head, body) = s.request("GET", "/taskpane.html", &[], "");
    assert_eq!(status, 200);
    assert!(head.contains("content-type: text/html"));
    assert!(body.contains("taskpane.js"));
    assert_eq!(s.request("GET", "/taskpane.js", &[], "").0, 200);
}

#[test]
fn serve_limits_request_bodies() {
    let s = serve(&["--http"]);
    let mut tcp = TcpStream::connect(("127.0.0.1", s.port)).unwrap();
    let auth = format!("Bearer {}", s.token);
    write!(
        tcp,
        "POST /v1/tools/run_simulation HTTP/1.1\r\nHost: localhost\r\nAuthorization: {auth}\r\nContent-Length: {}\r\n\r\n{{",
        9 << 20
    )
    .unwrap();
    let mut resp = String::new();
    let _ = tcp.read_to_string(&mut resp);
    assert!(resp.starts_with("HTTP/1.1 413"), "{resp}");
}

#[test]
fn serve_allows_only_configured_origins() {
    let s = serve(&["--http", "--allow-origin", "https://addin.example"]);
    let own = format!("http://localhost:{}", s.port);
    for origin in [own.as_str(), "https://addin.example"] {
        let (status, head, _) = s.request(
            "OPTIONS",
            "/v1/tools/run_simulation",
            &[("Origin", origin)],
            "",
        );
        assert_eq!(status, 204);
        assert!(head.contains(&format!("access-control-allow-origin: {origin}")));
        assert!(head.contains("access-control-allow-headers: authorization"));
        assert!(!head.contains("access-control-allow-origin: *"));
    }
    let evil = [("Origin", "https://evil.example")];
    let (status, head, _) = s.request("OPTIONS", "/v1/tools/run_simulation", &evil, "");
    assert_eq!(status, 403);
    assert!(!head.contains("access-control-allow-origin"));
    let auth = format!("Bearer {}", s.token);
    let evil_with_token = [("Origin", "https://evil.example"), ("Authorization", &auth)];
    assert_eq!(
        s.request("POST", "/v1/tools/list_templates", &evil_with_token, "{}")
            .0,
        403
    );
    // A browser call from an allowed origin gets the CORS header on the real response too.
    let allowed = [
        ("Origin", "https://addin.example"),
        ("Authorization", &auth),
    ];
    let (status, head, _) = s.request("POST", "/v1/tools/list_templates", &allowed, "{}");
    assert_eq!(status, 200);
    assert!(head.contains("access-control-allow-origin: https://addin.example"));
    // Wildcards are refused at start.
    let out = Command::new(env!("CARGO_BIN_EXE_8ball"))
        .args(["serve", "--http", "--port", "0", "--allow-origin", "*"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
}

#[test]
fn serve_speaks_https_with_a_given_certificate() {
    let dir = std::env::temp_dir().join(format!("8ball-serve-tls-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let (cert, key) = (dir.join("localhost.crt"), dir.join("localhost.key"));
    let made = Command::new("openssl")
        .args(["req", "-x509", "-newkey", "ec", "-pkeyopt"])
        .args(["ec_paramgen_curve:P-256", "-nodes", "-days", "2"])
        .args([
            "-subj",
            "/CN=localhost",
            "-addext",
            "subjectAltName=DNS:localhost",
        ])
        .args(["-addext", "basicConstraints=critical,CA:FALSE", "-keyout"])
        .args([&key, Path::new("-out"), &cert])
        .stderr(Stdio::null())
        .status();
    if !made.is_ok_and(|s| s.success()) {
        eprintln!("skipping: openssl is not available to make a test certificate");
        return;
    }
    let s = serve(&[
        "--tls-cert",
        cert.to_str().unwrap(),
        "--tls-key",
        key.to_str().unwrap(),
    ]);
    let mut roots = rustls::RootCertStore::empty();
    use rustls::pki_types::{CertificateDer, ServerName, pem::PemObject};
    roots
        .add(CertificateDer::from_pem_file(&cert).unwrap())
        .unwrap();
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let config = rustls::ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .unwrap()
        .with_root_certificates(roots)
        .with_no_client_auth();
    let conn =
        rustls::ClientConnection::new(Arc::new(config), ServerName::try_from("localhost").unwrap())
            .unwrap();
    let tcp = TcpStream::connect(("127.0.0.1", s.port)).unwrap();
    let auth = format!("Bearer {}", s.token);
    let origin = format!("https://localhost:{}", s.port);
    let (status, head, body) = exchange(
        rustls::StreamOwned::new(conn, tcp),
        "POST",
        "/v1/tools/run_simulation",
        &[("Authorization", &auth), ("Origin", &origin)],
        &json!({ "path": futura(), "seed": 1 }).to_string(),
    );
    assert_eq!(status, 200, "{body}");
    assert!(head.contains(&format!("access-control-allow-origin: {origin}")));
    let v: Value = serde_json::from_str(&body).unwrap();
    assert_eq!(v["outputs"][0]["name"], "profit");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn serve_rejects_unreadable_tls_files() {
    let out = Command::new(env!("CARGO_BIN_EXE_8ball"))
        .args(["serve", "--port", "0", "--tls-cert", "/nonexistent.crt"])
        .args(["--tls-key", "/nonexistent.key"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&out.stderr).contains("cannot read certificate"));
}

#[test]
fn serve_refuses_foreign_host_headers() {
    // A rebinding page reaches 127.0.0.1 under its own name, which shows in Host.
    let s = serve(&["--http"]);
    let auth = format!("Bearer {}", s.token);
    for (host, want) in [
        ("evil.example:4888", 403),
        ("127.0.0.1.evil.example", 403),
        ("127.0.0.1:1", 200),
        ("[::1]:1", 200),
    ] {
        let mut tcp = TcpStream::connect(("127.0.0.1", s.port)).unwrap();
        let body = r#"{"id": "futura-apartments"}"#;
        write!(
            tcp,
            "POST /v1/tools/get_template HTTP/1.1\r\nHost: {host}\r\nAuthorization: {auth}\r\nContent-Length: {}\r\n\r\n{body}",
            body.len()
        )
        .unwrap();
        let mut resp = String::new();
        let _ = tcp.read_to_string(&mut resp);
        assert!(
            resp.starts_with(&format!("HTTP/1.1 {want}")),
            "{host}: {resp}"
        );
    }
}
