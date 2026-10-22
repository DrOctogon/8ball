//! Dev-only HTTP bridge: serves the desktop commands on 127.0.0.1 so the UI can run in a
//! regular browser (screenshots, Playwright end-to-end tests). Not part of the shipped app.
//!
//! Run:  cargo run -p eightball-desktop --features dev-bridge --bin dev-bridge
//! Then: VITE_BRIDGE=1 npm run dev   (Vite proxies /invoke to this server)

use std::sync::Mutex;
use std::sync::atomic::AtomicBool;

use eightball_desktop_lib as app;
use serde_json::{Value, json};

const ADDR: &str = "127.0.0.1:1430";

fn arg<T: serde::de::DeserializeOwned>(args: &Value, key: &str) -> Option<T> {
    args.get(key)
        .and_then(|v| serde_json::from_value(v.clone()).ok())
}

fn main() {
    let server = tiny_http::Server::http(ADDR).expect("bind 127.0.0.1:1430");
    eprintln!("8ball dev bridge on http://{ADDR}");
    let last: Mutex<Option<std::sync::Arc<eightball_sim::SimResult>>> = Mutex::new(None);
    let cancel = AtomicBool::new(false);
    for mut req in server.incoming_requests() {
        let cmd = req.url().trim_start_matches("/invoke/").to_string();
        let mut body = String::new();
        let _ = req.as_reader().read_to_string(&mut body);
        let args: Value = serde_json::from_str(&body).unwrap_or(Value::Null);
        let s = |v: &str| {
            args.get(v)
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string()
        };
        let out: Result<Value, Value> = match cmd.as_str() {
            "validate_model" => Ok(json!(app::validate_model(&s("text"), &s("format")))),
            "model_to_yaml" => app::model_to_yaml(args["model"].clone())
                .map(|v| json!(v))
                .map_err(|e| json!(e)),
            "templates" => Ok(json!(app::templates())),
            "dist_preview" => app::dist_preview(args["dist"].clone(), arg(&args, "truncate"))
                .map(|v| json!(v))
                .map_err(|e| json!(e)),
            "run_simulation" => app::run_model(
                &s("text"),
                arg(&args, "trials"),
                arg(&args, "seed"),
                arg(&args, "sampling"),
                &cancel,
                None,
            )
            .map(|r| {
                *last.lock().expect("lock") = Some(r.result.clone());
                json!(r)
            })
            .map_err(|e| json!(e)),
            "certainty" => match last
                .lock()
                .expect("lock")
                .as_ref()
                .and_then(|r| r.output(&s("output")).map(|o| o.values.clone()))
            {
                Some(v) => Ok(json!(app::certainty_of(
                    &v,
                    arg(&args, "min"),
                    arg(&args, "max")
                ))),
                None => Err(json!({ "kind": "error", "message": "no results" })),
            },
            "sensitivity" => app::sobol_for(&s("text"), arg(&args, "samples").unwrap_or(4096))
                .map(|v| json!(v))
                .map_err(|e| json!(e)),
            "cancel_simulation" => Ok(Value::Null),
            other => Err(
                json!({ "kind": "error", "message": format!("dev bridge: unsupported command {other}") }),
            ),
        };
        let (status, payload) = match out {
            Ok(v) => (200, v),
            Err(e) => (400, e),
        };
        let header =
            tiny_http::Header::from_bytes("Content-Type", "application/json").expect("header");
        let _ = req.respond(
            tiny_http::Response::from_string(payload.to_string())
                .with_status_code(status)
                .with_header(header),
        );
    }
}
