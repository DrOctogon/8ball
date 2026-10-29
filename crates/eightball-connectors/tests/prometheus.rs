//! Only scripted loopback HTTP; no live Prometheus/VictoriaMetrics dependency.
use std::io::{Read, Write};
use std::net::TcpListener;
use std::process::Command;

use eightball_connectors::{Fetched, Request, fetch};
use serde_json::json;

fn request(endpoint: &str) -> Request {
    Request::Prometheus {
        endpoint: endpoint.into(),
        query: "rate(http_requests_total{job=\"a&b +/雪\"}[5m])".into(),
        start: 0.25,
        end: 100_000.25,
        step: 2.0,
        bearer_token_env: None,
    }
}

fn matrix(series: serde_json::Value) -> String {
    json!({"status":"success","data":{"resultType":"matrix","result":series}}).to_string()
}

fn serve(status: &str, body: &str, credential: Option<&str>) -> (Result<Fetched, String>, String) {
    serve_bytes(status, body.as_bytes(), "", credential)
}

fn serve_bytes(
    status: &str,
    body: &[u8],
    encoding: &str,
    credential: Option<&str>,
) -> (Result<Fetched, String>, String) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let endpoint = format!(
        "http://{}/select/tenant/prometheus/",
        listener.local_addr().unwrap()
    );
    let mut response = format!(
        "HTTP/1.1 {status}\r\nContent-Length: {}\r\nLocation: http://127.0.0.1:1/stolen\r\n{encoding}Connection: close\r\n\r\n",
        body.len()
    ).into_bytes();
    response.extend_from_slice(body);
    let server = std::thread::spawn(move || {
        let (mut socket, _) = listener.accept().unwrap();
        socket
            .set_read_timeout(Some(std::time::Duration::from_secs(5)))
            .unwrap();
        let mut received = Vec::new();
        let mut buf = [0u8; 1024];
        while !received.windows(4).any(|w| w == b"\r\n\r\n") {
            let n = socket.read(&mut buf).unwrap();
            assert!(n > 0);
            received.extend_from_slice(&buf[..n]);
        }
        let _ = socket.write_all(&response);
        String::from_utf8(received).unwrap()
    });
    let mut req = request(&endpoint);
    if let Request::Prometheus {
        bearer_token_env, ..
    } = &mut req
    {
        *bearer_token_env = credential.map(str::to_owned);
    }
    let result = fetch(&req).map_err(|e| e.to_string());
    (result, server.join().unwrap())
}

#[test]
fn prometheus_request_contract_and_encoded_prefix() {
    let req = request("https://metrics.example/prefix");
    let mut serialized = serde_json::to_value(&req).unwrap();
    assert_eq!(serialized["source"], "prometheus");
    assert!(serialized.get("bearer_token_env").is_none());
    assert_eq!(
        serde_json::from_value::<Request>(serialized.clone()).unwrap(),
        req
    );
    serialized["bearer_token_env"] = json!("METRICS_TOKEN");
    assert!(serde_json::from_value::<Request>(serialized).is_ok());
    let (result, wire) = serve("200 OK", &matrix(json!([])), None);
    let f = result.unwrap();
    assert_eq!(f.to_csv(), "id,timestamp,value\n");
    assert!(wire.starts_with("GET /select/tenant/prometheus/api/v1/query_range?query=rate(http_requests_total%7Bjob%3D%22a%26b%20%2B%2F%E9%9B%AA%22%7D%5B5m%5D)&start=0.25&end=100000.25&step=2 HTTP/1.1\r\n"), "{wire}");
    assert!(
        f.url
            .ends_with("/select/tenant/prometheus/api/v1/query_range")
    );
    assert!(!f.url.contains('?'));
}

#[test]
fn prometheus_canonical_ids_csv_special_values_and_gaps() {
    let body = matrix(json!([
        {"metric":{"z":"line\n\"quote\",comma","__name__":"cpu","a":"x"},
         "values":[[2.5,"NaN"],[0.25,"1.5"],[3.75,"+Inf"],[4.0,"-Inf"],[5.0,"-2e1"]]},
        {"metric":{"a":"x,z=y"},"values":[[1.0,"3"]]},
        {"metric":{"a":"x","z":"y"},"values":[[1.0,"4"]]}
    ]));
    let f = serve("200 OK", &body, None).0.unwrap();
    assert_eq!(f.to_csv(), include_str!("fixtures/prometheus.csv"));
    assert_eq!(
        f.values,
        [
            Some(1.5),
            None,
            None,
            None,
            Some(-20.0),
            Some(4.0),
            Some(3.0)
        ]
    );
    assert_eq!(f.labels[..5], ["0.25", "2.5", "3.75", "4", "5"]);
    let reordered = body.replace("\"a\":\"x\",\"z\":\"y\"", "\"z\":\"y\",\"a\":\"x\"");
    assert_eq!(
        f.to_csv(),
        serve("200 OK", &reordered, None).0.unwrap().to_csv()
    );
    let legacy = eightball_connectors::parse_fred_csv("GDP", "date,GDP\n2024-01-01,1\n").unwrap();
    assert!(
        serde_json::to_value(legacy)
            .unwrap()
            .get("series_ids")
            .is_none()
    );
}

#[test]
fn prometheus_rejects_malformed_matrices_and_duplicates() {
    let malformed = [
        r#"{"status":"success","data":{"resultType":"vector","result":[]}}"#.to_owned(),
        r#"{"status":"success"}"#.to_owned(),
        r#"{"status":"error","errorType":"bad_data","error":"secret"}"#.to_owned(),
        "not JSON secret".into(),
        matrix(json!([{"metric":{},"values":[[1.0,"bogus"]]}])),
        matrix(json!([{"metric":{},"values":[[1.0,2.0]]}])),
        matrix(json!([{"metric":{},"values":[["1","2"]]}])),
        matrix(json!([{"metric":{},"values":[[1.0,"2",3]]}])),
        matrix(json!([{"metric":{"job":1},"values":[]}])),
        matrix(json!([{"metric":{},"histograms":[],"values":[]}])),
        matrix(json!([{"metric":{},"values":[[1.0,"2"],[1.0,"3"]]}])),
        matrix(json!([{"metric":{},"values":[[1.0,"2"]]},{"metric":{},"values":[]}])),
        matrix(json!([{"metric":{},"values":[[-1.0,"2"]]}])),
        matrix(json!([{"metric":{},"values":[[100001.0,"2"]]}])),
        r#"{"status":"success","data":{"resultType":"matrix","result":[{"metric":{"a":"x","a":"y"},"values":[]}]}}"#.to_owned(),
    ];
    for body in malformed {
        let e = serve("200 OK", &body, None).0.unwrap_err();
        assert!(!e.contains("secret"), "{e}");
    }
    for value in ["Inf", "inf", "nan", "+NaN", "1e999", "", " 1", "1 "] {
        let body = matrix(json!([{"metric":{},"values":[[1.0,value]]}]));
        assert!(serve("200 OK", &body, None).0.is_err(), "{value}");
    }
}

#[test]
fn prometheus_status_errors_and_no_redirects() {
    for status in ["401 Unauthorized", "500 Internal Server Error", "302 Found"] {
        let e = serve(status, "secret", None).0.unwrap_err();
        assert!(e.contains(&status[..3]), "{e}");
        assert!(!e.contains("secret"));
    }
}

#[test]
fn prometheus_bounds() {
    let oversized = " ".repeat(8 * 1024 * 1024 + 1);
    assert!(
        serve("200 OK", &oversized, None)
            .0
            .unwrap_err()
            .contains("8 MiB")
    );
    let series: Vec<_> = (0..1001)
        .map(|i| json!({"metric":{"id":i.to_string()},"values":[]}))
        .collect();
    assert!(
        serve("200 OK", &matrix(json!(series)), None)
            .0
            .unwrap_err()
            .contains("1000 series")
    );
    let samples: Vec<_> = (1..=100_001)
        .map(|i| json!([i as f64 - 0.75, "1"]))
        .collect();
    let body = matrix(json!([{"metric":{},"values":samples}]));
    assert!(
        serve("200 OK", &body, None)
            .0
            .unwrap_err()
            .contains("100000 samples")
    );
    let samples: Vec<_> = (1..2000).map(|i| json!([i, "1"])).collect();
    let body = matrix(json!([{"metric":{"large":"x".repeat(20000)},"values":samples}]));
    assert!(
        serve("200 OK", &body, None)
            .0
            .unwrap_err()
            .contains("32 MiB")
    );
}

#[test]
fn prometheus_rejects_invalid_inputs_before_connecting() {
    for endpoint in [
        "ftp://localhost",
        "localhost",
        "http://",
        "http://u:secret@localhost",
        "http://localhost?token=secret",
        "http://localhost/#secret",
        "http://localhost\\@evil",
        "http://localhost:99999",
        "http://localhost/a\nb",
        "http://%75ser%40localhost",
    ] {
        let e = fetch(&request(endpoint)).unwrap_err().to_string();
        assert!(e.contains("endpoint"), "{endpoint}: {e}");
        assert!(!e.contains("secret"));
    }
    for (start, end, step) in [
        (f64::NAN, 1., 1.),
        (0., f64::INFINITY, 1.),
        (0., 1., 0.),
        (0., 1., -1.),
        (0., 1., f64::NAN),
        (2., 1., 1.),
        (0., 100000., 1.),
        (-f64::MAX, f64::MAX, 1.),
    ] {
        let mut req = request("http://127.0.0.1:1");
        if let Request::Prometheus {
            start: s,
            end: e,
            step: p,
            ..
        } = &mut req
        {
            (*s, *e, *p) = (start, end, step);
        }
        let e = fetch(&req).unwrap_err().to_string();
        assert!(!e.contains("HTTP request"), "{e}");
    }
    let mut req = request("http://127.0.0.1:1");
    if let Request::Prometheus {
        bearer_token_env, ..
    } = &mut req
    {
        *bearer_token_env = Some("inline secret!".into());
    }
    let e = fetch(&req).unwrap_err().to_string();
    assert!(e.contains("identifier"));
    assert!(!e.contains("inline secret!"));
}

#[test]
fn prometheus_rejects_oversized_decoded_gzip() {
    // gzip of an empty matrix followed by 16 MiB of spaces (only ~16 KiB on the wire).
    let body = include_bytes!("fixtures/prometheus-oversized.json.gz");
    let error = serve_bytes("200 OK", body, "Content-Encoding: gzip\r\n", None)
        .0
        .unwrap_err();
    assert!(error.contains("8 MiB"), "{error}");
}

#[test]
fn prometheus_rejects_partial_responses_without_echoing_warning_text() {
    for marker in [
        json!({"warnings": ["secret: partial response"]}),
        json!({"isPartial": true}),
        json!({"partial": true}),
    ] {
        let mut body: serde_json::Value = serde_json::from_str(&matrix(json!([]))).unwrap();
        body.as_object_mut()
            .unwrap()
            .extend(marker.as_object().unwrap().clone());
        let e = serve("200 OK", &body.to_string(), None).0.unwrap_err();
        assert!(e.contains("partial") || e.contains("warning"), "{e}");
        assert!(!e.contains("secret"));
    }
}

#[test]
fn prometheus_loopback_auth_never_uses_an_environment_proxy() {
    if std::env::var_os("EIGHTBALL_PROMETHEUS_PROXY_CHILD").is_some() {
        for endpoint in [
            "http://127.0.0.1:1",
            "HTTP://127.0.0.1:1",
            "hTtP://127.0.0.1:1",
        ] {
            let mut req = request(endpoint);
            if let Request::Prometheus {
                bearer_token_env, ..
            } = &mut req
            {
                *bearer_token_env = Some("EIGHTBALL_PROXY_TEST_TOKEN".into());
            }
            let e = fetch(&req).unwrap_err().to_string();
            assert!(!e.contains("proxy-secret-token"));
        }
        return;
    }
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let proxy = std::thread::spawn(move || {
        let (mut socket, _) = listener.accept().unwrap();
        socket
            .set_read_timeout(Some(std::time::Duration::from_secs(5)))
            .unwrap();
        let mut buf = [0; 4096];
        let n = socket.read(&mut buf).unwrap_or(0);
        let _ = socket.write_all(
            b"HTTP/1.1 502 Bad Gateway\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
        );
        n
    });
    let mut command = Command::new(std::env::current_exe().unwrap());
    command
        .args([
            "--exact",
            "prometheus_loopback_auth_never_uses_an_environment_proxy",
        ])
        .env("EIGHTBALL_PROMETHEUS_PROXY_CHILD", "1")
        .env("EIGHTBALL_PROXY_TEST_TOKEN", "proxy-secret-token")
        .env("NO_PROXY", "")
        .env("no_proxy", "");
    for key in [
        "ALL_PROXY",
        "all_proxy",
        "HTTP_PROXY",
        "http_proxy",
        "HTTPS_PROXY",
        "https_proxy",
    ] {
        command.env(key, format!("http://{address}"));
    }
    let status = command.status().unwrap();
    // Wake the proxy if the child correctly made no connection to it.
    if let Ok(socket) = std::net::TcpStream::connect(address) {
        let _ = socket.shutdown(std::net::Shutdown::Both);
    }
    assert_eq!(
        proxy.join().unwrap(),
        0,
        "loopback request reached the proxy"
    );
    assert!(status.success());
}

#[test]
fn prometheus_credentials_are_header_only_and_redacted() {
    // Subprocess environment avoids unsafe, process-global set_var in parallel tests.
    if std::env::var_os("EIGHTBALL_PROMETHEUS_AUTH_CHILD").is_none() {
        let status = Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "prometheus_credentials_are_header_only_and_redacted",
            ])
            .env("EIGHTBALL_PROMETHEUS_AUTH_CHILD", "1")
            .env("EIGHTBALL_TEST_METRICS_TOKEN", "super-secret-token==")
            .env("EIGHTBALL_TEST_INVALID_TOKEN", "invalid\r\nsecret")
            .status()
            .unwrap();
        assert!(status.success());
        return;
    }
    let mut remote = request("http://192.0.2.1:1");
    if let Request::Prometheus {
        bearer_token_env, ..
    } = &mut remote
    {
        *bearer_token_env = Some("EIGHTBALL_TEST_METRICS_TOKEN".into());
    }
    let e = fetch(&remote).unwrap_err().to_string();
    assert!(e.contains("HTTPS"), "{e}");
    assert!(!e.contains("super-secret-token"));
    for (status, body) in [
        ("200 OK", matrix(json!([]))),
        ("401 Unauthorized", "super-secret-token==".into()),
        (
            "200 OK",
            r#"{"status":"error","error":"super-secret-token=="}"#.into(),
        ),
        ("200 OK", r#"{"status":"super-secret-token=="}"#.into()),
    ] {
        let (result, wire) = serve(status, &body, Some("EIGHTBALL_TEST_METRICS_TOKEN"));
        assert!(
            wire.to_lowercase()
                .contains("authorization: bearer super-secret-token==\r\n")
        );
        assert!(!wire.lines().next().unwrap().contains("secret"));
        let shown = match result {
            Ok(f) => format!("{} {:?}", f.to_csv(), serde_json::to_value(f).unwrap()),
            Err(e) => e,
        };
        assert!(!shown.contains("super-secret-token"));
    }
    let mut req = request("http://127.0.0.1:1");
    if let Request::Prometheus {
        bearer_token_env, ..
    } = &mut req
    {
        *bearer_token_env = Some("EIGHTBALL_TEST_INVALID_TOKEN".into());
    }
    let e = fetch(&req).unwrap_err().to_string();
    assert!(e.contains("invalid bearer credential"));
    assert!(!e.contains("secret"));
}
