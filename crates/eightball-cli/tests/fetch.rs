//! Fetch-specific CLI checks against a scripted loopback server.
use std::io::{Read, Write};
use std::net::TcpListener;
use std::process::Command;

#[test]
fn fetch_prometheus_long_csv_and_explicit_parameters() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let endpoint = format!("http://{}", listener.local_addr().unwrap());
    let server = std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        stream
            .set_read_timeout(Some(std::time::Duration::from_secs(5)))
            .unwrap();
        let mut wire = Vec::new();
        let mut buf = [0u8; 1024];
        while !wire.windows(4).any(|w| w == b"\r\n\r\n") {
            let n = stream.read(&mut buf).unwrap();
            assert!(n > 0);
            wire.extend_from_slice(&buf[..n]);
        }
        let body = r#"{"status":"success","data":{"resultType":"matrix","result":[{"metric":{"job":"local"},"values":[[-0.5,"2"],[0.5,"NaN"]]}]}}"#;
        write!(
            stream,
            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        )
        .unwrap();
    });
    let output = Command::new(env!("CARGO_BIN_EXE_8ball"))
        .args([
            "fetch",
            "prometheus",
            "--endpoint",
            &endpoint,
            "--query",
            "up",
            "--start",
            "-0.5",
            "--end",
            "0.5",
            "--step",
            "0.5",
        ])
        .output()
        .unwrap();
    server.join().unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        "id,timestamp,value\n\"{\"\"job\"\":\"\"local\"\"}\",-0.5,2\n\"{\"\"job\"\":\"\"local\"\"}\",0.5,\n"
    );
}

#[test]
fn fetch_prometheus_requires_explicit_range_and_validates_endpoint() {
    let output = Command::new(env!("CARGO_BIN_EXE_8ball"))
        .args([
            "fetch",
            "prometheus",
            "--endpoint",
            "http://localhost",
            "--query",
            "up",
        ])
        .output()
        .unwrap();
    assert!(!output.status.success());
    let error = String::from_utf8_lossy(&output.stderr);
    for flag in ["--start", "--end", "--step"] {
        assert!(error.contains(flag), "{error}");
    }
    let output = Command::new(env!("CARGO_BIN_EXE_8ball"))
        .args([
            "fetch",
            "prometheus",
            "--endpoint",
            "http://user:secret@localhost",
            "--query",
            "up",
            "--start",
            "0",
            "--end",
            "1",
            "--step",
            "1",
        ])
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(!String::from_utf8_lossy(&output.stderr).contains("secret"));
    assert!(output.stdout.is_empty());
}

#[test]
fn fetch_sdmx_explains_oecd_and_shows_examples() {
    let output = Command::new(env!("CARGO_BIN_EXE_8ball"))
        .args([
            "fetch", "sdmx", "--agency", "oecd", "--flow", "X", "--key", "Y",
        ])
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("Cloudflare"));
    for (source, example) in [
        ("sdmx", "--agency ecb --flow EXR"),
        ("bls", "--series CUUR0000SA0"),
        ("treasury", "--filter security_desc:eq:Treasury%20Bills"),
        ("nasa-power", "--parameter T2M"),
        ("open-meteo", "--variable temperature_2m_mean"),
        ("eia", "--facet stateid=CO --facet sectorid=RES"),
        ("gb-carbon", "--from 2024-01-01 --to 2024-12-31"),
        ("url", "--json-path 'data.items[*]'"),
        ("pageviews", "--article \"Monte Carlo method\""),
    ] {
        let output = Command::new(env!("CARGO_BIN_EXE_8ball"))
            .args(["fetch", source, "--help"])
            .output()
            .unwrap();
        assert!(
            String::from_utf8_lossy(&output.stdout).contains(example),
            "{source}"
        );
    }
}

#[test]
fn fetch_open_meteo_notes_the_non_commercial_free_tier() {
    // An invalid date fails before any request, after the notice.
    let output = Command::new(env!("CARGO_BIN_EXE_8ball"))
        .args([
            "fetch",
            "open-meteo",
            "--lat",
            "51.5",
            "--lon",
            "-0.1",
            "--variable",
            "temperature_2m_mean",
            "--start",
            "2024-02-30",
            "--end",
            "2024-03-01",
        ])
        .env_remove("OPEN_METEO_API_KEY")
        .output()
        .unwrap();
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("non-commercial use only"), "{stderr}");
    assert!(stderr.contains("not a YYYY-MM-DD date"), "{stderr}");
}
