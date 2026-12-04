//! `8ball data refresh` and snapshot checks against a scripted loopback Prometheus server.
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::Path;
use std::process::{Command, Output};

use serde_json::Value;

fn bin(args: &[&str], model: &Path) -> Output {
    Command::new(env!("CARGO_BIN_EXE_8ball"))
        .args(args)
        .arg(model)
        .output()
        .unwrap()
}

fn json(o: &Output) -> Value {
    serde_json::from_slice(&o.stdout)
        .unwrap_or_else(|_| panic!("{}", String::from_utf8_lossy(&o.stdout)))
}

/// Answers one query_range request with a two-sample matrix.
fn serve_once() -> (String, std::thread::JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let endpoint = format!("http://{}", listener.local_addr().unwrap());
    let server = std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut wire = Vec::new();
        let mut buf = [0u8; 1024];
        while !wire.windows(4).any(|w| w == b"\r\n\r\n") {
            let n = stream.read(&mut buf).unwrap();
            assert!(n > 0);
            wire.extend_from_slice(&buf[..n]);
        }
        let body = r#"{"status":"success","data":{"resultType":"matrix","result":[{"metric":{"job":"a"},"values":[[0,"1"],[60,"2"]]}]}}"#;
        write!(
            stream,
            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        )
        .unwrap();
    });
    (endpoint, server)
}

#[test]
fn refresh_writes_snapshot_and_metadata_and_runs_stay_offline() {
    let dir = std::env::temp_dir().join(format!("8ball-refresh-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let (endpoint, server) = serve_once();
    let model = dir.join("m.8ball.yaml");
    std::fs::write(
        &model,
        format!(
            "schema: 8ball/v0\nname: snap\nsettings: {{ trials: 200, seed: 1 }}\n\
             assumptions:\n  x: {{ dist: {{ type: normal, mean: 1, sd: 1 }} }}\noutputs: {{ x: {{}} }}\n\
             data:\n  load:\n    source: data/load.csv\n    max_age_days: 30\n    units: requests/s\n\
             \x20   fetch: {{ source: prometheus, endpoint: '{endpoint}', query: up, start: 0, end: 60, step: 60 }}\n"
        ),
    )
    .unwrap();

    // Before the first refresh: a validation error naming the command; runs refuse too.
    let v = bin(&["--json", "validate"], &model);
    assert_eq!(v.status.code(), Some(1));
    let d = &json(&v)[0]["diagnostics"][0];
    assert_eq!(d["code"], "E015");
    assert!(
        d["message"]
            .as_str()
            .unwrap()
            .contains(&format!("8ball data refresh {} load", model.display())),
        "{d}"
    );
    assert_eq!(bin(&["run"], &model).status.code(), Some(1));

    let r = bin(&["--json", "data", "refresh"], &model);
    server.join().unwrap();
    assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
    let r = json(&r);
    assert_eq!(r["refreshed"][0]["name"], "load");
    assert_eq!(r["refreshed"][0]["values"], 2);
    let csv = std::fs::read(dir.join("data/load.csv")).unwrap();
    let meta: Value = serde_json::from_str(
        &std::fs::read_to_string(dir.join("data/load.csv.meta.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(meta["request"]["source"], "prometheus");
    assert_eq!(meta["url"], format!("{endpoint}/api/v1/query_range"));
    assert_eq!(meta["units"], "requests/s", "the entry overrides units");
    assert_eq!(meta["adjustment"], "unknown");
    assert!(meta["fetched_at"].as_str().unwrap().ends_with('Z'));
    assert_eq!(meta["sha256"].as_str().unwrap().len(), 64);
    let sha = eightball_sha(&csv);
    assert_eq!(meta["sha256"], sha);

    // Fresh snapshot: valid, and the run reports its attribution (no network: the server is gone).
    let v = bin(&["--json", "validate"], &model);
    assert!(v.status.success(), "{}", String::from_utf8_lossy(&v.stdout));
    let run = bin(&["--json", "run"], &model);
    assert!(run.status.success());
    let run = json(&run);
    assert!(
        run["attribution"][0]
            .as_str()
            .unwrap()
            .starts_with("load: Prometheus"),
        "{run}"
    );
    let text = String::from_utf8(bin(&["run"], &model).stdout).unwrap();
    assert!(text.contains("data sources:\n  load: Prometheus"), "{text}");

    // Hand edit → W009; old fetched_at beyond max_age_days → W008. Both are warnings only.
    std::fs::write(dir.join("data/load.csv"), "id,timestamp,value\n").unwrap();
    let mut old = meta.clone();
    old["fetched_at"] = "2000-01-01T00:00:00Z".into();
    std::fs::write(dir.join("data/load.csv.meta.json"), old.to_string()).unwrap();
    let v = bin(&["--json", "validate"], &model);
    assert!(v.status.success());
    let codes: Vec<String> = json(&v)[0]["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .map(|d| d["code"].as_str().unwrap().to_string())
        .collect();
    assert!(
        codes.contains(&"W008".into()) && codes.contains(&"W009".into()),
        "{codes:?}"
    );
    let run = json(&bin(&["--json", "run"], &model));
    let warnings = run["warnings"].to_string();
    assert!(
        warnings.contains("days old") && warnings.contains("SHA-256"),
        "{warnings}"
    );
}

fn eightball_sha(bytes: &[u8]) -> String {
    eightball_model::snapshot::sha256_hex(bytes)
}

#[test]
fn data_sources_lists_the_catalog() {
    let out = Command::new(env!("CARGO_BIN_EXE_8ball"))
        .args(["--json", "data", "sources"])
        .output()
        .unwrap();
    assert!(out.status.success());
    let v = json(&out);
    let rows = v["sources"].as_array().unwrap();
    assert_eq!(rows.len(), eightball_connectors::catalog().len());
    let govuk = rows.iter().find(|r| r["name"] == "holidays_govuk").unwrap();
    assert_eq!(govuk["key"], "none");
    assert!(
        govuk["licence"]
            .as_str()
            .unwrap()
            .contains("Open Government Licence")
    );
    let text = Command::new(env!("CARGO_BIN_EXE_8ball"))
        .args(["data", "sources"])
        .output()
        .unwrap();
    let text = String::from_utf8(text.stdout).unwrap();
    assert!(text.contains("needs EIA_API_KEY"), "{text}");
}
