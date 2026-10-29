//! The assistant against a scripted OpenAI-compatible server (no real model needed).

use std::sync::{Arc, Mutex};

use eightball_ai::*;
use serde_json::{Value, json};

/// A local chat-completions server replying with `replies` in order; records the requests.
fn mock(replies: Vec<&'static str>) -> (Provider, Arc<Mutex<Vec<Value>>>) {
    let server = tiny_http::Server::http("127.0.0.1:0").unwrap();
    let port = server.server_addr().to_ip().unwrap().port();
    let seen = Arc::new(Mutex::new(vec![]));
    let log = seen.clone();
    std::thread::spawn(move || {
        for (i, mut req) in server.incoming_requests().enumerate() {
            let mut body = String::new();
            req.as_reader().read_to_string(&mut body).unwrap();
            log.lock()
                .unwrap()
                .push(serde_json::from_str::<Value>(&body).unwrap_or(Value::Null));
            let reply = replies.get(i).copied().unwrap_or("no more replies");
            let out =
                json!({ "choices": [{ "message": { "role": "assistant", "content": reply } }] });
            req.respond(tiny_http::Response::from_string(out.to_string()))
                .unwrap();
        }
    });
    (
        Provider::OpenAiCompatible {
            base_url: format!("http://127.0.0.1:{port}/v1"),
            model: "test".into(),
            api_key: None,
        },
        seen,
    )
}

const BROKEN: &str = "Here you go:\n```yaml\nschema: 8ball/v0\nname: Launch\nassumptions:\n  units: { dist: { type: triangular, min: 800, mode: 1200, max: 2000 } }\nformulas:\n  profit: units * price - 15000\noutputs:\n  profit: {}\n```\nAssumed a $25 price.";
const FIXED: &str = "```yaml\nschema: 8ball/v0\nname: Launch\ninputs:\n  price: 25\nassumptions:\n  units: { dist: { type: triangular, min: 800, mode: 1200, max: 2000 } }\nformulas:\n  profit: units * price - 15000\noutputs:\n  profit: { certainty: { min: 0 } }\n```";

#[test]
fn builds_a_model_and_repairs_it_from_engine_diagnostics() {
    let (p, seen) = mock(vec![BROKEN, FIXED]);
    let b = build_model(&p, "a product launch with uncertain unit sales", None, 3).unwrap();
    assert!(b.ok, "{:?}", b.problems);
    assert_eq!(b.attempts, 2);
    assert!(b.yaml.contains("price: 25"));
    // The repair request quoted the engine's error about the undefined name.
    let reqs = seen.lock().unwrap();
    let second = reqs[1]["messages"].as_array().unwrap();
    let feedback = second.last().unwrap()["content"].as_str().unwrap();
    assert!(feedback.contains("price"), "{feedback}");
    // The system prompt carries the format guide.
    assert!(
        reqs[0]["messages"][0]["content"]
            .as_str()
            .unwrap()
            .contains("Distributions")
    );
    // The model runs.
    let m = eightball_model::io::from_yaml_str(&b.yaml).unwrap();
    assert!(
        eightball_sim::run(
            &m,
            &eightball_sim::RunOptions {
                trials: Some(100),
                seed: Some(1),
                ..Default::default()
            }
        )
        .is_ok()
    );
}

#[test]
fn gives_up_after_the_repair_budget() {
    let (p, _) = mock(vec![BROKEN, BROKEN]);
    let b = build_model(&p, "x", None, 1).unwrap();
    assert!(!b.ok);
    assert!(b.problems.iter().any(|x| x.contains("price")));
}

#[test]
fn explains_with_computed_numbers_only() {
    let (p, seen) = mock(vec!["Profit averages about $18,300."]);
    let m = eightball_model::io::from_yaml_str(&extract_yaml(FIXED).unwrap()).unwrap();
    let r = eightball_sim::run(
        &m,
        &eightball_sim::RunOptions {
            trials: Some(2000),
            seed: Some(1),
            ..Default::default()
        },
    )
    .unwrap();
    let text = explain(&p, &m, &r).unwrap();
    assert!(text.contains("18,300"));
    let sent = seen.lock().unwrap()[0]["messages"][1]["content"]
        .as_str()
        .unwrap()
        .to_string();
    assert!(
        sent.contains("\"mean\"") && sent.contains("\"probability\""),
        "{sent}"
    );
}

#[test]
fn review_merges_lint_and_model_findings() {
    let (p, _) = mock(vec![
        "Findings: [{\"severity\": \"medium\", \"path\": \"assumptions.units\", \"issue\": \"Range may be narrow\", \"suggestion\": \"Widen\"}]",
    ]);
    let text = "schema: 8ball/v0\nname: t\ninputs: { c: 5 }\nassumptions:\n  u: { dist: { type: uniform, min: 0, max: 1 } }\nformulas:\n  y: c * 2\noutputs:\n  y: {}\n  u: {}\n";
    let f = review(&p, text).unwrap();
    assert!(f.iter().any(|x| x.issue.contains("W103")), "{f:?}"); // engine lint: y has no uncertainty
    assert!(f.iter().any(|x| x.issue == "Range may be narrow"));
}

#[test]
fn elicitation() {
    let d = elicit(80.0, 100.0, 150.0, Some(0.0), None).unwrap();
    let dist = eightball_stats::dist::Dist::from_model(&d, None).unwrap();
    assert!((dist.ppf(0.5) - 100.0).abs() < 1e-6);
    assert!((dist.ppf(0.9) - 150.0).abs() < 1e-6);
    assert!(elicit(100.0, 90.0, 150.0, None, None).is_err());
    let (p, _) = mock(vec![
        "{\"low\": 2.5, \"likely\": 3, \"high\": 4.5, \"lower\": 0, \"upper\": null}",
    ]);
    let d = elicit_text(
        &p,
        "Probably 3 months, could be as quick as 2.5 or drag to 4.5",
    )
    .unwrap();
    let dist = eightball_stats::dist::Dist::from_model(&d, None).unwrap();
    assert!((dist.ppf(0.1) - 2.5).abs() < 1e-6);
}

#[test]
fn embedded_authoring_example_is_a_valid_model() {
    let yaml = extract_yaml(GUIDE).expect("guide has a YAML example");
    let (_, diagnostics) = check(&yaml).expect("guide example parses");
    assert!(
        diagnostics
            .iter()
            .all(|d| d.severity != eightball_model::Severity::Error),
        "{diagnostics:?}"
    );
}

#[test]
fn providers() {
    assert!(!Provider::ollama("qwen2.5").is_cloud());
    assert!(
        Provider::Anthropic {
            model: "m".into(),
            api_key: "k".into()
        }
        .is_cloud()
    );
    assert_eq!(
        extract_yaml("schema: 8ball/v0\nname: x"),
        Some("schema: 8ball/v0\nname: x\n".into())
    );
}
