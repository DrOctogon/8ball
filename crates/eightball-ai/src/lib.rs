//! # eightball-ai
//!
//! The assistant behind the desktop app and `8ball ask`: build a model from a description,
//! explain simulation results in plain language, review a model, and turn expert judgements into
//! distributions. Local models are the default (Ollama, LM Studio, llama.cpp — all through their
//! OpenAI-compatible endpoints); cloud models (OpenAI, Anthropic) are opt-in with the user's key.
//!
//! Model output is never trusted blindly: generated models are validated by the engine and
//! repaired in a loop from the diagnostics; explanations get the computed statistics only.

use std::time::Duration;

use eightball_model::{Diagnostic, Model, Severity, io};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

pub const GUIDE: &str = include_str!("guide.md");

fn credential_alias(var: &str) -> &str {
    match var {
        "OPENAI_API_KEY" => "openai",
        "ANTHROPIC_API_KEY" => "anthropic",
        "EIGHTBALL_LLM_KEY" => "llm",
        _ => var,
    }
}

#[derive(Debug, thiserror::Error)]
pub enum AiError {
    #[error("{0}")]
    Config(String),
    #[error("could not reach the model at {url}: {message}")]
    Http { url: String, message: String },
    #[error("unexpected reply from the model: {0}")]
    Reply(String),
}

/// Where completions come from.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Provider {
    /// Any OpenAI-compatible chat endpoint: Ollama (`http://127.0.0.1:11434/v1`), LM Studio
    /// (`:1234/v1`), llama.cpp server (`:8080/v1`), or OpenAI itself with a key.
    OpenAiCompatible {
        base_url: String,
        model: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        api_key: Option<String>,
    },
    /// Anthropic Messages API (cloud; needs the user's key).
    Anthropic { model: String, api_key: String },
}

impl Provider {
    pub fn ollama(model: &str) -> Provider {
        Provider::OpenAiCompatible {
            base_url: "http://127.0.0.1:11434/v1".into(),
            model: model.into(),
            api_key: None,
        }
    }

    /// Whether requests leave this machine.
    pub fn is_cloud(&self) -> bool {
        match self {
            Provider::Anthropic { .. } => true,
            Provider::OpenAiCompatible { base_url, .. } => {
                !(base_url.contains("127.0.0.1")
                    || base_url.contains("localhost")
                    || base_url.contains("[::1]"))
            }
        }
    }

    /// Parse `ollama:<model>`, `lmstudio:<model>`, `llamacpp:<model>`, `openai:<model>`
    /// (OPENAI_API_KEY), `anthropic:<model>` (ANTHROPIC_API_KEY) or `<base-url>#<model>`.
    pub fn from_spec(spec: &str) -> Result<Provider, AiError> {
        let secret_key = |var: &str| {
            eightball_secrets::get(var)
                .map_err(|e| AiError::Config(e.to_string()))?
                .ok_or_else(|| {
                    AiError::Config(format!(
                        "store {var} with `8ball credentials set {}` or set the environment variable",
                        credential_alias(var)
                    ))
                })
        };
        let local = |base: &str, model: &str| Provider::OpenAiCompatible {
            base_url: base.into(),
            model: model.into(),
            api_key: None,
        };
        if let Some((url, model)) = spec.split_once('#') {
            let cloud = local(url, model).is_cloud();
            // The key is optional. A local server must still work where no keychain service
            // exists (headless Linux); a remote endpoint reports the keychain problem.
            let api_key = match eightball_secrets::get("EIGHTBALL_LLM_KEY") {
                Ok(k) => k,
                Err(_) if !cloud => None,
                Err(e) => return Err(AiError::Config(e.to_string())),
            };
            return Ok(Provider::OpenAiCompatible {
                base_url: url.into(),
                model: model.into(),
                api_key,
            });
        }
        let (kind, model) = spec.split_once(':').ok_or_else(|| {
            AiError::Config(format!(
                "'{spec}': use e.g. ollama:qwen2.5:7b or anthropic:<model>"
            ))
        })?;
        Ok(match kind {
            "ollama" => local("http://127.0.0.1:11434/v1", model),
            "lmstudio" => local("http://127.0.0.1:1234/v1", model),
            "llamacpp" => local("http://127.0.0.1:8080/v1", model),
            "openai" => Provider::OpenAiCompatible {
                base_url: "https://api.openai.com/v1".into(),
                model: model.into(),
                api_key: Some(secret_key("OPENAI_API_KEY")?),
            },
            "anthropic" => Provider::Anthropic {
                model: model.into(),
                api_key: secret_key("ANTHROPIC_API_KEY")?,
            },
            other => return Err(AiError::Config(format!("unknown provider '{other}'"))),
        })
    }

    /// `EIGHTBALL_LLM` if set, else the first model of a running local server.
    pub fn default_provider() -> Result<Provider, AiError> {
        if let Ok(spec) = std::env::var("EIGHTBALL_LLM") {
            return Provider::from_spec(&spec);
        }
        for (base, models) in detect_local() {
            if let Some(m) = models.into_iter().find(|m| !m.contains("embed")) {
                return Ok(Provider::OpenAiCompatible {
                    base_url: base,
                    model: m,
                    api_key: None,
                });
            }
        }
        Err(AiError::Config(
            "no local model found: start Ollama (`ollama serve`, then `ollama pull qwen2.5:7b`), LM Studio or llama.cpp, \
             or set EIGHTBALL_LLM (e.g. ollama:qwen2.5:7b); cloud keys can be stored with `8ball credentials set`"
                .into(),
        ))
    }

    pub fn label(&self) -> String {
        match self {
            Provider::OpenAiCompatible {
                base_url, model, ..
            } => format!("{model} @ {base_url}"),
            Provider::Anthropic { model, .. } => format!("{model} @ Anthropic"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Message {
    pub role: String,
    pub content: String,
}

impl Message {
    pub fn user(s: impl Into<String>) -> Message {
        Message {
            role: "user".into(),
            content: s.into(),
        }
    }
    pub fn assistant(s: impl Into<String>) -> Message {
        Message {
            role: "assistant".into(),
            content: s.into(),
        }
    }
}

fn agent(timeout: u64) -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(timeout)))
        .http_status_as_error(false)
        .build()
        .into()
}

fn post(url: &str, headers: &[(&str, String)], body: &Value) -> Result<Value, AiError> {
    let mut req = agent(600)
        .post(url)
        .header("Content-Type", "application/json");
    for (k, v) in headers {
        req = req.header(*k, v);
    }
    let mut resp = req.send(body.to_string()).map_err(|e| AiError::Http {
        url: url.into(),
        message: e.to_string(),
    })?;
    let status = resp.status();
    let text = resp
        .body_mut()
        .read_to_string()
        .map_err(|e| AiError::Http {
            url: url.into(),
            message: e.to_string(),
        })?;
    if !status.is_success() {
        return Err(AiError::Http {
            url: url.into(),
            message: format!(
                "HTTP {status}: {}",
                text.chars().take(400).collect::<String>()
            ),
        });
    }
    serde_json::from_str(&text).map_err(|e| {
        AiError::Reply(format!(
            "{e}: {}",
            text.chars().take(200).collect::<String>()
        ))
    })
}

/// One chat completion.
pub fn chat(p: &Provider, system: &str, messages: &[Message]) -> Result<String, AiError> {
    match p {
        Provider::OpenAiCompatible {
            base_url,
            model,
            api_key,
        } => {
            let url = format!("{}/chat/completions", base_url.trim_end_matches('/'));
            let mut msgs = vec![json!({ "role": "system", "content": system })];
            msgs.extend(
                messages
                    .iter()
                    .map(|m| json!({ "role": m.role, "content": m.content })),
            );
            let headers: Vec<(&str, String)> = api_key
                .iter()
                .map(|k| ("Authorization", format!("Bearer {k}")))
                .collect();
            let v = post(
                &url,
                &headers,
                &json!({ "model": model, "messages": msgs, "temperature": 0.2, "stream": false }),
            )?;
            v["choices"][0]["message"]["content"]
                .as_str()
                .map(str::to_string)
                .ok_or_else(|| AiError::Reply(v.to_string().chars().take(300).collect()))
        }
        Provider::Anthropic { model, api_key } => {
            let url = "https://api.anthropic.com/v1/messages";
            let headers = [
                ("x-api-key", api_key.clone()),
                ("anthropic-version", "2023-06-01".to_string()),
            ];
            let msgs: Vec<Value> = messages
                .iter()
                .map(|m| json!({ "role": m.role, "content": m.content }))
                .collect();
            let v = post(
                url,
                &headers,
                &json!({ "model": model, "max_tokens": 8000, "system": system, "messages": msgs, "temperature": 0.2 }),
            )?;
            let text: String = v["content"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|b| b["text"].as_str())
                .collect();
            if text.is_empty() {
                Err(AiError::Reply(v.to_string().chars().take(300).collect()))
            } else {
                Ok(text)
            }
        }
    }
}

/// Local servers that answer, with their models (Ollama, LM Studio, llama.cpp).
pub fn detect_local() -> Vec<(String, Vec<String>)> {
    let mut out = vec![];
    for base in [
        "http://127.0.0.1:11434/v1",
        "http://127.0.0.1:1234/v1",
        "http://127.0.0.1:8080/v1",
    ] {
        let Ok(mut r) = agent(2).get(&format!("{base}/models")).call() else {
            continue;
        };
        if !r.status().is_success() {
            continue;
        }
        let Ok(text) = r.body_mut().read_to_string() else {
            continue;
        };
        let models: Vec<String> = serde_json::from_str::<Value>(&text)
            .ok()
            .and_then(|v| v["data"].as_array().cloned())
            .unwrap_or_default()
            .iter()
            .filter_map(|m| m["id"].as_str().map(str::to_string))
            .collect();
        out.push((base.to_string(), models));
    }
    out
}

// ---------------------------------------------------------------------------------------------
// Building models

/// The YAML in a reply: a ```yaml fenced block, else the text from `schema:` on.
pub fn extract_yaml(reply: &str) -> Option<String> {
    for fence in ["```yaml", "```yml", "```"] {
        if let Some(start) = reply.find(fence) {
            let rest = &reply[start + fence.len()..];
            let body = rest.split_once("```").map_or(rest, |(b, _)| b);
            if body.contains("schema:") {
                return Some(body.trim_matches('\n').trim().to_string() + "\n");
            }
        }
    }
    reply
        .find("schema:")
        .map(|i| reply[i..].trim().to_string() + "\n")
}

/// Engine diagnostics for model text: parse errors, schema, formulas, lint.
pub fn check(text: &str) -> Result<(Model, Vec<Diagnostic>), String> {
    let m = io::from_yaml_str(text).map_err(|e| match (e.line, e.column) {
        (Some(l), Some(c)) => format!("YAML error at line {l}, column {c}: {}", e.message),
        _ => format!("YAML error: {}", e.message),
    })?;
    let mut d = eightball_model::validate(&m);
    if d.iter().all(|x| !matches!(x.code, "E002" | "E003")) {
        match eightball_formula::Program::compile(&m) {
            Err(more) => d.extend(more),
            Ok(_) => d.extend(eightball_sim::lint::lint(&m)),
        }
    }
    Ok((m, d))
}

#[derive(Debug, Clone, Serialize)]
pub struct Built {
    /// Final model text (valid when `ok`).
    pub yaml: String,
    pub ok: bool,
    /// Remaining problems (warnings, or errors when not ok).
    pub problems: Vec<String>,
    /// Model replies, one per attempt.
    pub attempts: usize,
    pub transcript: Vec<Message>,
}

const BUILDER: &str = "You build quantitative risk models for 8ball, a Monte Carlo simulation tool. \
Reply with ONE complete model in a ```yaml block and, after it, at most three short sentences \
stating the key assumptions you made. Use realistic ranges, name things clearly, add labels, \
and mark the outputs the user cares about.\n\n";

/// Build (or revise) a model from a description, repairing it until the engine accepts it.
/// `current` is an existing model to modify, if any.
pub fn build_model(
    p: &Provider,
    request: &str,
    current: Option<&str>,
    max_repairs: usize,
) -> Result<Built, AiError> {
    let system = format!("{BUILDER}{GUIDE}");
    let first = match current {
        Some(cur) => format!(
            "Here is the current model:\n```yaml\n{cur}```\n\nChange it as follows: {request}"
        ),
        None => format!("Build a model for: {request}"),
    };
    let mut transcript = vec![Message::user(first)];
    let mut last_yaml = String::new();
    let mut problems = vec![];
    for attempt in 1..=max_repairs + 1 {
        let reply = chat(p, &system, &transcript)?;
        transcript.push(Message::assistant(reply.clone()));
        let feedback = match extract_yaml(&reply) {
            None => "Your reply did not contain the model. Reply with the complete model in a ```yaml block.".to_string(),
            Some(yaml) => {
                last_yaml = yaml.clone();
                match check(&yaml) {
                    Err(parse) => {
                        problems = vec![parse.clone()];
                        format!("The model does not parse: {parse}\nReply with the corrected complete model.")
                    }
                    Ok((_, diags)) => {
                        problems = diags.iter().map(|d| format!("{} {} {}: {}", sev(d), d.code, d.path, d.message)).collect();
                        let errors: Vec<&String> = problems.iter().filter(|x| x.starts_with("error")).collect();
                        if errors.is_empty() {
                            return Ok(Built { yaml, ok: true, problems, attempts: attempt, transcript });
                        }
                        format!(
                            "8ball found these errors:\n{}\nReply with the corrected complete model in a ```yaml block.",
                            errors.iter().map(|s| format!("- {s}")).collect::<Vec<_>>().join("\n")
                        )
                    }
                }
            }
        };
        transcript.push(Message::user(feedback));
    }
    Ok(Built {
        yaml: last_yaml,
        ok: false,
        problems,
        attempts: max_repairs + 1,
        transcript,
    })
}

fn sev(d: &Diagnostic) -> &'static str {
    if d.severity == Severity::Error {
        "error"
    } else {
        "warning"
    }
}

// ---------------------------------------------------------------------------------------------
// Explaining results and reviewing models

/// Compact facts about a run (what the explanation may use).
pub fn result_facts(model: &Model, r: &eightball_sim::SimResult) -> Value {
    json!({
        "model": model.name,
        "description": model.description,
        "trials": r.receipt.trials_run,
        "outputs": r.outputs.iter().map(|o| {
            let s = o.summary.as_ref();
            let pct = |p: f64| o.percentiles.iter().find(|(q, _)| (q - p).abs() < 1e-9).map(|x| x.1);
            json!({
                "name": o.name, "label": o.label,
                "mean": s.map(|s| s.mean), "std": s.map(|s| s.std),
                "p5": pct(0.05), "p50": pct(0.5), "p95": pct(0.95),
                "certainty": o.certainty.as_ref().map(|c| json!({ "min": c.min, "max": c.max, "probability": c.certainty })),
                "top_drivers": o.sensitivity.iter().take(3).map(|x| json!({ "assumption": x.assumption, "share_of_variance": x.contribution_to_variance, "rank_correlation": x.rank_correlation })).collect::<Vec<_>>(),
            })
        }).collect::<Vec<_>>(),
        "warnings": r.warnings,
    })
}

const EXPLAINER: &str = "You explain Monte Carlo simulation results to a business reader. Use ONLY \
the numbers given; never invent figures. In 4–6 sentences: the expected outcome and its range \
(5th–95th percentile), the probability of the target or loss if given, the main drivers of \
uncertainty, and one practical next step. Plain language, no jargon, no headings.";

pub fn explain(
    p: &Provider,
    model: &Model,
    r: &eightball_sim::SimResult,
) -> Result<String, AiError> {
    let facts = result_facts(model, r);
    chat(
        p,
        EXPLAINER,
        &[Message::user(format!(
            "Results:\n{}",
            serde_json::to_string_pretty(&facts).expect("json")
        ))],
    )
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Finding {
    pub severity: String,
    #[serde(default)]
    pub path: String,
    pub issue: String,
    #[serde(default)]
    pub suggestion: String,
}

const REVIEWER: &str = "You review 8ball simulation models like a senior risk analyst. Look for: \
implausible distribution ranges or shapes, missing uncertainty (constants that are really \
uncertain), missing correlations between related assumptions, double counting, unit mistakes, \
formulas that do not match the description, and outputs that do not answer the question. \
Reply with a JSON array only: [{\"severity\": \"high|medium|low\", \"path\": \"assumptions.x\", \
\"issue\": \"…\", \"suggestion\": \"…\"}]. At most 8 findings; [] if the model is sound.";

/// Engine lint plus an LLM critique.
pub fn review(p: &Provider, text: &str) -> Result<Vec<Finding>, AiError> {
    let (_, diags) = check(text).map_err(AiError::Config)?;
    let mut findings: Vec<Finding> = diags
        .iter()
        .map(|d| Finding {
            severity: if d.severity == Severity::Error {
                "high".into()
            } else {
                "medium".into()
            },
            path: d.path.clone(),
            issue: format!("{}: {}", d.code, d.message),
            suggestion: String::new(),
        })
        .collect();
    let lint = if diags.is_empty() {
        "none".to_string()
    } else {
        diags
            .iter()
            .map(|d| format!("{} {}: {}", d.code, d.path, d.message))
            .collect::<Vec<_>>()
            .join("\n")
    };
    let reply = chat(
        p,
        &format!("{REVIEWER}\n\n{GUIDE}"),
        &[Message::user(format!(
            "Model:\n```yaml\n{text}```\nEngine lint already reported:\n{lint}"
        ))],
    )?;
    let json_part = reply
        .find('[')
        .and_then(|a| reply.rfind(']').map(|b| &reply[a..=b]))
        .ok_or_else(|| AiError::Reply(reply.chars().take(300).collect()))?;
    let mut llm: Vec<Finding> =
        serde_json::from_str(json_part).map_err(|e| AiError::Reply(format!("{e}")))?;
    findings.append(&mut llm);
    Ok(findings)
}

// ---------------------------------------------------------------------------------------------
// Expert elicitation

/// A Metalog distribution through an expert's low / most-likely / high judgement, read as the
/// 10th, 50th and 90th percentiles (bounds optional). Errors if the judgement is incoherent.
pub fn elicit(
    p10: f64,
    p50: f64,
    p90: f64,
    lower: Option<f64>,
    upper: Option<f64>,
) -> Result<eightball_model::Distribution, String> {
    if !(p10 < p50 && p50 < p90) {
        return Err("need low < most likely < high".into());
    }
    if lower.is_some_and(|l| l >= p10) || upper.is_some_and(|u| u <= p90) {
        return Err("bounds must lie outside the low/high judgements".into());
    }
    let text = format!(
        "{{\"type\":\"metalog\",\"quantiles\":[[0.1,{p10}],[0.5,{p50}],[0.9,{p90}]]{}{}}}",
        lower.map(|l| format!(",\"lower\":{l}")).unwrap_or_default(),
        upper.map(|u| format!(",\"upper\":{u}")).unwrap_or_default()
    );
    let d: eightball_model::Distribution =
        serde_json::from_str(&text).map_err(|e| e.to_string())?;
    // The engine must accept it (feasible Metalog).
    eightball_stats::dist::Dist::from_model(&d, None)
        .map_err(|e| format!("these judgements give an invalid distribution: {e}"))?;
    Ok(d)
}

const ELICITOR: &str = "Turn an expert's judgement about one uncertain quantity into numbers. \
Reply with JSON only: {\"low\": p10, \"likely\": p50, \"high\": p90, \"lower\": hard minimum or null, \
\"upper\": hard maximum or null}. 'Low' and 'high' are values the expert thinks are 10% likely to \
be beaten in each direction. Use the expert's units.";

/// Natural-language judgement → Metalog distribution (via `elicit`).
pub fn elicit_text(
    p: &Provider,
    judgement: &str,
) -> Result<eightball_model::Distribution, AiError> {
    let reply = chat(p, ELICITOR, &[Message::user(judgement.to_string())])?;
    let j = reply
        .find('{')
        .and_then(|a| reply.rfind('}').map(|b| &reply[a..=b]))
        .ok_or_else(|| AiError::Reply(reply.chars().take(200).collect()))?;
    let v: Value = serde_json::from_str(j).map_err(|e| AiError::Reply(e.to_string()))?;
    let f = |k: &str| v[k].as_f64();
    let (Some(lo), Some(mid), Some(hi)) = (f("low"), f("likely"), f("high")) else {
        return Err(AiError::Reply(format!("missing numbers in {v}")));
    };
    elicit(lo, mid, hi, f("lower"), f("upper")).map_err(AiError::Reply)
}
