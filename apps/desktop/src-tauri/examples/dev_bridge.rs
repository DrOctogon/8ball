//! Dev-only HTTP bridge: serves the desktop commands on 127.0.0.1 so the UI can run in a
//! regular browser (screenshots, Playwright end-to-end tests). Not part of the shipped app.
//!
//! Run:  cargo run -p eightball-desktop --features dev-bridge --bin dev-bridge
//! Then: VITE_BRIDGE=1 npm run dev   (Vite proxies /invoke to this server)

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

use eightball_desktop_lib as app;
use serde_json::{Value, json};

const ADDR: &str = "127.0.0.1:1430";

fn arg<T: serde::de::DeserializeOwned>(args: &Value, key: &str) -> Option<T> {
    args.get(key)
        .and_then(|v| serde_json::from_value(v.clone()).ok())
}

fn respond(req: tiny_http::Request, out: Result<Value, Value>) {
    let (status, payload) = match out {
        Ok(v) => (200, v),
        Err(e) => (400, e),
    };
    let header = tiny_http::Header::from_bytes("Content-Type", "application/json").expect("header");
    let _ = req.respond(
        tiny_http::Response::from_string(payload.to_string())
            .with_status_code(status)
            .with_header(header),
    );
}

fn main() {
    let server = tiny_http::Server::http(ADDR).expect("bind 127.0.0.1:1430");
    eprintln!("8ball dev bridge on http://{ADDR}");
    let last: Mutex<Option<std::sync::Arc<eightball_sim::SimResult>>> = Mutex::new(None);
    let cancel = AtomicBool::new(false);
    // Frontier sweeps run off the request loop, so progress polls and Cancel are served meanwhile.
    let frontier_cancel = Arc::new(AtomicBool::new(false));
    let frontier_progress: Arc<Mutex<Option<eightball_opt::FrontierProgress>>> = Arc::default();
    // Test-only pacing: Playwright sets this so a fast machine cannot finish a sweep before Cancel.
    let frontier_delay = std::env::var("EIGHTBALL_TEST_FRONTIER_DELAY_MS")
        .ok()
        .and_then(|v| v.parse().ok())
        .map(std::time::Duration::from_millis);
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
        if cmd == "frontier" {
            let (cancel, progress) = (frontier_cancel.clone(), frontier_progress.clone());
            cancel.store(false, Ordering::Relaxed);
            *progress.lock().expect("lock") = None;
            let (text, path) = (s("text"), arg::<String>(&args, "path"));
            let points = arg(&args, "points").unwrap_or(10);
            let (max_candidates, trials) = (arg(&args, "maxCandidates"), arg(&args, "trials"));
            std::thread::spawn(move || {
                let (start, events) = (std::time::Instant::now(), AtomicU32::new(0));
                let report = |p| {
                    *progress.lock().expect("lock") = Some(p);
                    if let Some(d) = frontier_delay {
                        // Event n is due at start + n·d: oversleeping (busy hosts) does not add up.
                        let due = start + d * events.fetch_add(1, Ordering::Relaxed);
                        std::thread::sleep(
                            due.saturating_duration_since(std::time::Instant::now()),
                        );
                    }
                };
                let out = app::frontier_model(
                    &text,
                    path.as_deref(),
                    points,
                    max_candidates,
                    trials,
                    &cancel,
                    Some(&report),
                );
                respond(req, out.map(|v| json!(v)).map_err(|e| json!(e)));
            });
            continue;
        }
        let out: Result<Value, Value> = match cmd.as_str() {
            "validate_model" => Ok(json!(app::validate_model(&s("text"), &s("format")))),
            "model_to_yaml" => app::model_to_yaml(args["model"].clone())
                .map(|v| json!(v))
                .map_err(|e| json!(e)),
            "templates" => Ok(json!(app::templates())),
            "analyze_series" => serde_json::from_value::<app::SeriesRequest>(args["req"].clone())
                .map_err(|e| json!({ "kind": "error", "message": e.to_string() }))
                .and_then(|r| {
                    app::analyze_series(&r)
                        .map(|v| json!(v))
                        .map_err(|e| json!(e))
                }),
            "engine_call" => app::engine_call(&s("tool"), &args["args"]).map_err(|e| json!(e)),
            "refresh_data" => app::refresh_data(
                &s("text"),
                &s("modelPath"),
                &arg::<Vec<String>>(&args, "names").unwrap_or_default(),
            )
            .map_err(|e| json!(e)),
            "data_sources" => app::data_sources().map_err(|e| json!(e)),
            "excel_cells" => app::excel_cells(&s("path"))
                .map(|v| json!(v))
                .map_err(|e| json!(e)),
            "import_excel" => app::import_excel(
                &s("path"),
                &arg::<Vec<String>>(&args, "outputs").unwrap_or_default(),
                &args["uncertain"],
                args["iterate"].as_bool().unwrap_or(false),
            )
            .map_err(|e| json!(e)),
            "fetch_preview" => app::fetch_preview(&args["request"]).map_err(|e| json!(e)),
            "fetch_save" => app::fetch_save(&args["request"], &s("output")).map_err(|e| json!(e)),
            "dist_preview" => app::dist_preview(args["dist"].clone(), arg(&args, "truncate"))
                .map(|v| json!(v))
                .map_err(|e| json!(e)),
            "run_simulation" => app::run_model(
                &s("text"),
                arg::<String>(&args, "path").as_deref(),
                arg(&args, "trials"),
                arg(&args, "seed"),
                arg(&args, "sampling"),
                &cancel,
                None,
            )
            .map(|r| {
                *last.lock().expect("lock") = Some(r.result.clone());
                if let Some(p) = arg::<String>(&args, "path") {
                    let _ = eightball_store::History::for_model(std::path::Path::new(&p))
                        .record_run(&s("text"), &r.result, "run");
                }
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
            "sensitivity" => app::sobol_for(
                &s("text"),
                arg(&args, "samples").unwrap_or(4096),
                arg::<String>(&args, "path").as_deref(),
            )
            .map(|v| json!(v))
            .map_err(|e| json!(e)),
            "cancel_simulation" => {
                frontier_cancel.store(true, Ordering::Relaxed);
                Ok(Value::Null)
            }
            // Bridge only: the Tauri app emits `frontier-progress` events instead.
            "frontier_progress" => Ok(json!(*frontier_progress.lock().expect("lock"))),
            "ai_status" => Ok(json!(app::ai_status(
                arg::<String>(&args, "llm").as_deref()
            ))),
            "ai_build" => app::ai_build(
                &s("request"),
                arg::<String>(&args, "current").as_deref(),
                arg::<String>(&args, "llm").as_deref(),
            )
            .map(|v| json!(v))
            .map_err(|e| json!(e)),
            "ai_explain" => app::ai_explain(
                &s("text"),
                arg::<String>(&args, "path").as_deref(),
                arg::<String>(&args, "llm").as_deref(),
            )
            .map(|v| json!(v))
            .map_err(|e| json!(e)),
            "ai_review" => app::ai_review(&s("text"), arg::<String>(&args, "llm").as_deref())
                .map(|v| json!(v))
                .map_err(|e| json!(e)),
            "ai_elicit" => {
                let f = |k: &str| arg::<f64>(&args, k);
                let q = match (f("low"), f("likely"), f("high")) {
                    (Some(a), Some(b), Some(c)) => Some([a, b, c]),
                    _ => None,
                };
                app::ai_elicit(
                    arg::<String>(&args, "judgement").as_deref(),
                    q,
                    (f("min"), f("max")),
                    arg::<String>(&args, "llm").as_deref(),
                )
                .map(|v| json!(v))
                .map_err(|e| json!(e))
            }
            "optimize" => app::optimize_model(
                &s("text"),
                arg::<String>(&args, "path").as_deref(),
                arg(&args, "maxCandidates"),
                arg(&args, "trials"),
                &cancel,
                None,
            )
            .map(|v| json!(v))
            .map_err(|e| json!(e)),
            "apply_solution" => {
                app::apply_solution(&s("text"), arg(&args, "decisions").unwrap_or_default())
                    .map(|v| json!(v))
                    .map_err(|e| json!(e))
            }
            "overlay" | "scatter" => match last.lock().expect("lock").as_ref() {
                None => Err(json!({ "kind": "error", "message": "no results" })),
                Some(r) if cmd == "overlay" => app::overlay_of(
                    r,
                    &arg::<Vec<String>>(&args, "names").unwrap_or_default(),
                    arg(&args, "bins").unwrap_or(50),
                )
                .map(|v| json!(v))
                .map_err(|e| json!(e)),
                Some(r) => app::scatter_of(r, &s("x"), &s("y"), arg(&args, "max").unwrap_or(2000))
                    .map(|v| json!(v))
                    .map_err(|e| json!(e)),
            },
            "read_text" => app::read_text(&s("path"))
                .map(|t| json!(t))
                .map_err(|e| json!(e)),
            "write_text" => app::write_text(&s("path"), &s("text"))
                .map(|()| Value::Null)
                .map_err(|e| json!(e)),
            // Loopback unless the test asks otherwise: CI machines may have no LAN address.
            "share_start" => app::share_start(
                &s("path"),
                Some(arg(&args, "bind").unwrap_or([127, 0, 0, 1].into())),
            )
            .map(|v| json!(v))
            .map_err(|e| json!(e)),
            "share_status" => Ok(json!(app::share_status())),
            "share_stop" => {
                app::share_stop();
                Ok(Value::Null)
            }
            "share_fetch" => app::share_fetch(&s("url"), &s("code"))
                .map(|v| json!(v))
                .map_err(|e| json!(e)),
            "set_passphrase" => {
                eightball_crypt::remember(&s("passphrase"));
                Ok(Value::Null)
            }
            "tornado" => app::tornado_for(
                &s("text"),
                &arg::<Vec<f64>>(&args, "percentiles").unwrap_or_default(),
                arg::<String>(&args, "path").as_deref(),
            )
            .map(|v| json!(v))
            .map_err(|e| json!(e)),
            "history_log" => app::history_log(&s("path"))
                .map(|v| json!(v))
                .map_err(|e| json!(e)),
            "history_snapshot" => app::history_snapshot(&s("path"), &s("text"), &s("message"))
                .map(|v| json!(v))
                .map_err(|e| json!(e)),
            "history_text" => app::history_text(&s("path"), &s("id"))
                .map(|v| json!(v))
                .map_err(|e| json!(e)),
            "history_branch" => app::history_branch(&s("path"), &s("name"))
                .map(|v| json!(v))
                .map_err(|e| json!(e)),
            "history_switch" => app::history_switch(&s("path"), &s("name"))
                .map(|v| json!(v))
                .map_err(|e| json!(e)),
            "history_diff" => app::history_diff(&s("path"), &s("from"), &s("text"))
                .map(|v| json!(v))
                .map_err(|e| json!(e)),
            "history_compare" => app::history_compare(
                &s("path"),
                &arg::<Vec<String>>(&args, "ids").unwrap_or_default(),
            )
            .map(|v| json!(v))
            .map_err(|e| json!(e)),
            "history_explain" => app::history_explain(
                &s("path"),
                &s("from"),
                &s("text"),
                arg(&args, "trials").unwrap_or(20_000),
            )
            .map(|v| json!(v))
            .map_err(|e| json!(e)),
            other => Err(
                json!({ "kind": "error", "message": format!("dev bridge: unsupported command {other}") }),
            ),
        };
        respond(req, out);
    }
}
