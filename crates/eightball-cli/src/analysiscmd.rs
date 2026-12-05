//! `8ball discover` (scenario discovery, PRIM), `8ball voi` (value of information), `8ball tree`
//! (decision trees) and other analyses over a model.

use std::path::PathBuf;
use std::process::ExitCode;

use serde_json::{Value, json};

#[derive(clap::Args)]
pub struct DiscoverArgs {
    file: PathBuf,
    /// Output to explain.
    #[arg(long)]
    output: String,
    /// Trials where the output is below this value are "interesting".
    #[arg(long, allow_hyphen_values = true)]
    below: Option<f64>,
    /// … or above this value.
    #[arg(long, allow_hyphen_values = true)]
    above: Option<f64>,
    /// Smallest share of interesting trials the suggested box must keep.
    #[arg(long, default_value_t = 0.5)]
    min_coverage: f64,
    #[arg(long)]
    trials: Option<u64>,
    #[arg(long)]
    seed: Option<u64>,
}

#[derive(clap::Args)]
pub struct VoiArgs {
    file: PathBuf,
    /// Output whose mean the decision maximizes.
    #[arg(long)]
    output: String,
    /// Minimize the output's mean instead.
    #[arg(long)]
    minimize: bool,
    /// Grid points per continuous decision.
    #[arg(long, default_value_t = 5)]
    levels: u64,
    #[arg(long)]
    trials: Option<u64>,
    #[arg(long)]
    seed: Option<u64>,
}

fn call(tool: &str, args: Value) -> Result<Value, ExitCode> {
    eightball_mcp::call(tool, &args).map_err(|e| {
        eprintln!("error: {e}");
        ExitCode::from(1)
    })
}

fn range(l: &Value) -> String {
    match (l["min"].as_f64(), l["max"].as_f64()) {
        (Some(a), Some(b)) => format!(
            "{a:.6} < {} < {b:.6}",
            l["assumption"].as_str().unwrap_or("")
        ),
        (Some(a), None) => format!("{} > {a:.6}", l["assumption"].as_str().unwrap_or("")),
        (None, Some(b)) => format!("{} < {b:.6}", l["assumption"].as_str().unwrap_or("")),
        _ => String::new(),
    }
}

pub fn discover(a: DiscoverArgs, as_json: bool) -> ExitCode {
    let r = match call(
        "scenario_discovery",
        json!({ "path": a.file, "output": a.output, "below": a.below, "above": a.above,
        "min_coverage": a.min_coverage, "trials": a.trials, "seed": a.seed }),
    ) {
        Ok(r) => r,
        Err(c) => return c,
    };
    if as_json {
        println!("{}", serde_json::to_string_pretty(&r).expect("json"));
        return ExitCode::SUCCESS;
    }
    println!(
        "{} in {:.1}% of {} trials",
        r["condition"].as_str().unwrap_or(""),
        100.0 * r["base_rate"].as_f64().unwrap_or(0.0),
        r["trials"]
    );
    match r["suggested"].as_u64() {
        None => println!("no box with enough coverage; try a lower --min-coverage"),
        Some(i) => {
            let b = &r["trajectory"][i as usize];
            println!(
                "\nsuggested scenario: coverage {:.0}%, density {:.0}% (×{:.1} the base rate)",
                100.0 * b["coverage"].as_f64().unwrap_or(0.0),
                100.0 * b["density"].as_f64().unwrap_or(0.0),
                b["density"].as_f64().unwrap_or(0.0) / r["base_rate"].as_f64().unwrap_or(1.0)
            );
            for l in b["limits"].as_array().into_iter().flatten() {
                println!("  {}", range(l));
            }
        }
    }
    ExitCode::SUCCESS
}

pub fn voi(a: VoiArgs, as_json: bool) -> ExitCode {
    let r = match call(
        "value_of_information",
        json!({ "path": a.file, "output": a.output, "minimize": a.minimize,
        "levels": a.levels, "trials": a.trials, "seed": a.seed }),
    ) {
        Ok(r) => r,
        Err(c) => return c,
    };
    if as_json {
        println!("{}", serde_json::to_string_pretty(&r).expect("json"));
        return ExitCode::SUCCESS;
    }
    let best = &r["alternatives"][r["best"].as_u64().unwrap_or(0) as usize];
    println!(
        "best alternative without more information: {} (mean {:.6})",
        best["decisions"],
        best["expected"].as_f64().unwrap_or(f64::NAN)
    );
    println!(
        "EVPI (perfect information on everything): {:.6}",
        r["evpi"].as_f64().unwrap_or(0.0)
    );
    println!("\n  {:<28}{:>14}{:>10}", "assumption", "EVPPI", "of EVPI");
    for e in r["evppi"].as_array().into_iter().flatten() {
        println!(
            "  {:<28}{:>14.6}{:>9.0}%",
            e["assumption"].as_str().unwrap_or(""),
            e["value"].as_f64().unwrap_or(0.0),
            100.0 * e["share_of_evpi"].as_f64().unwrap_or(0.0)
        );
    }
    for w in r["warnings"].as_array().into_iter().flatten() {
        println!("\nwarning: {}", w.as_str().unwrap_or(""));
    }
    ExitCode::SUCCESS
}

#[derive(clap::Args)]
pub struct BootstrapArgs {
    file: PathBuf,
    #[arg(long)]
    output: String,
    /// `resample` one simulation's trials, or repeat the simulation (`multi-sim`).
    #[arg(long, default_value = "resample")]
    method: String,
    #[arg(long, default_value_t = 200)]
    samples: u64,
    #[arg(long, default_value_t = 0.95)]
    confidence: f64,
    #[arg(long)]
    trials: Option<u64>,
    #[arg(long)]
    seed: Option<u64>,
}

#[derive(clap::Args)]
pub struct HierarchyArgs {
    /// Long-format data file with one series per leaf.
    file: PathBuf,
    /// Leaf id column (with --hierarchy).
    #[arg(long, requires = "hierarchy", conflicts_with = "keys")]
    id: Option<String>,
    /// Parent/child edges: JSON [{parent, child}] or CSV `parent,child`.
    #[arg(long)]
    hierarchy: Option<PathBuf>,
    /// Key columns that identify a leaf (nested unless --crossed), comma-separated.
    #[arg(long, value_delimiter = ',')]
    keys: Vec<String>,
    /// Aggregate every combination of keys (grouped totals) instead of nesting them.
    #[arg(long, requires = "keys")]
    crossed: bool,
    #[arg(long)]
    value: Option<String>,
    #[arg(long)]
    time: Option<String>,
    #[arg(long, default_value_t = 12)]
    horizon: u64,
    /// bottom_up, top_down, middle_out, ols, wls_struct, wls_var or mint_shrink.
    #[arg(long, default_value = "mint_shrink")]
    method: String,
    #[arg(long)]
    level: Option<u64>,
    /// Constrain reconciled forecasts and paths to be ≥ 0.
    #[arg(long)]
    non_negative: bool,
    /// Joint sample paths (0 = point forecasts only).
    #[arg(long, default_value_t = 1000)]
    paths: u64,
    #[arg(long)]
    measure: Option<String>,
    #[arg(long, value_delimiter = ',')]
    methods: Vec<String>,
    #[arg(long)]
    backtest_length: Option<u64>,
    #[arg(long, requires = "backtest_length")]
    stride: Option<u64>,
    #[arg(long)]
    seed: Option<u64>,
    /// Write node,period,base,forecast,lower,upper as CSV.
    #[arg(long)]
    out: Option<PathBuf>,
}

pub fn hierarchy(a: HierarchyArgs, as_json: bool) -> ExitCode {
    let mut args = json!({ "file": a.file, "horizon": a.horizon, "method": a.method, "paths": a.paths,
        "level": a.level, "measure": a.measure, "backtest_length": a.backtest_length, "stride": a.stride,
        "seed": a.seed, "value": a.value, "time": a.time });
    if let (Some(id), Some(h)) = (&a.id, &a.hierarchy) {
        args["id"] = json!(id);
        args["hierarchy"] = json!(h);
    } else if !a.keys.is_empty() {
        args["keys"] = json!(a.keys);
        args["crossed"] = json!(a.crossed);
    }
    if !a.methods.is_empty() {
        args["methods"] = json!(a.methods);
    }
    if a.non_negative {
        args["non_negative"] = json!(true);
    }
    let obj = args.as_object_mut().expect("object");
    obj.retain(|_, v| !v.is_null());
    let r = match call("forecast_hierarchy", args) {
        Ok(r) => r,
        Err(c) => return c,
    };
    let rec = &r["reconciliation"];
    let labels: Vec<&str> = rec["labels"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect();
    if let Some(out) = &a.out {
        let mut csv = String::from("node,period,base,forecast,lower,upper\n");
        for s in rec["series"].as_array().into_iter().flatten() {
            let id = s["id"].as_str().unwrap_or("");
            if id.starts_with(['=', '+', '-', '@']) || id.contains([',', '"', '\n']) {
                eprintln!("error: node id {id:?} is unsafe for CSV; use --json");
                return ExitCode::from(2);
            }
            for (k, l) in labels.iter().enumerate() {
                let f = |key: &str| {
                    s[key]
                        .get(k)
                        .and_then(Value::as_f64)
                        .map_or(String::new(), |v| v.to_string())
                };
                csv.push_str(&format!(
                    "{id},{l},{},{},{},{}\n",
                    f("base"),
                    f("forecast"),
                    f("lower"),
                    f("upper")
                ));
            }
        }
        if let Err(e) = std::fs::write(out, csv) {
            eprintln!("error: cannot write {}: {e}", out.display());
            return ExitCode::from(2);
        }
    }
    if as_json {
        println!("{}", serde_json::to_string_pretty(&r).expect("json"));
        return ExitCode::SUCCESS;
    }
    println!(
        "{} · {} nodes · horizon {}\n",
        rec["method"].as_str().unwrap_or(""),
        r["nodes"].as_array().map_or(0, Vec::len),
        labels.len()
    );
    println!(
        "  {:<28}{:<34}{:>12}{:>12}{:>26}",
        "node",
        "base method",
        "base",
        "reconciled",
        format!("{} interval", labels.first().unwrap_or(&""))
    );
    for s in rec["series"].as_array().into_iter().flatten() {
        let id = s["id"].as_str().unwrap_or("");
        let method = r["nodes"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|n| n["id"] == id)
            .and_then(|n| n["method"].as_str())
            .unwrap_or("(sum)");
        let g = |key: &str| s[key].get(0).and_then(Value::as_f64);
        let iv = match (g("lower"), g("upper")) {
            (Some(lo), Some(hi)) => format!("[{lo:.2}, {hi:.2}]"),
            _ => "—".into(),
        };
        println!(
            "  {:<28}{:<34}{:>12}{:>12.2}{:>26}",
            id,
            method,
            g("base").map_or("—".into(), |b| format!("{b:.2}")),
            g("forecast").unwrap_or(f64::NAN),
            iv
        );
    }
    for n in r["notes"]
        .as_array()
        .into_iter()
        .flatten()
        .chain(rec["notes"].as_array().into_iter().flatten())
    {
        println!("  note: {}", n.as_str().unwrap_or(""));
    }
    ExitCode::SUCCESS
}

#[derive(clap::Args)]
pub struct TableArgs {
    file: PathBuf,
    /// One or two decision variables, comma-separated.
    #[arg(long, value_delimiter = ',', required = true)]
    vars: Vec<String>,
    #[arg(long)]
    output: String,
    /// mean, median, std, percentile (with --p), prob_above/prob_below (with --threshold), cvar, …
    #[arg(long, default_value = "mean")]
    stat: String,
    #[arg(long)]
    p: Option<f64>,
    #[arg(long, allow_hyphen_values = true)]
    threshold: Option<f64>,
    /// Values per variable.
    #[arg(long, default_value_t = 5)]
    points: u64,
    /// Lower is better when picking the best cell.
    #[arg(long)]
    minimize: bool,
    #[arg(long)]
    trials: Option<u64>,
    #[arg(long)]
    seed: Option<u64>,
}

pub fn table(a: TableArgs, as_json: bool) -> ExitCode {
    let r = match call(
        "decision_table",
        json!({ "path": a.file, "variables": a.vars, "output": a.output, "stat": a.stat, "p": a.p,
        "threshold": a.threshold, "points": a.points, "minimize": a.minimize, "trials": a.trials, "seed": a.seed }),
    ) {
        Ok(r) => r,
        Err(c) => return c,
    };
    if as_json {
        println!("{}", serde_json::to_string_pretty(&r).expect("json"));
        return ExitCode::SUCCESS;
    }
    let vars: Vec<&str> = r["variables"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect();
    let cols: Vec<f64> = r["values"]
        .get(1)
        .and_then(Value::as_array)
        .map(|c| c.iter().filter_map(Value::as_f64).collect())
        .unwrap_or_default();
    println!(
        "{} of {} · {} trials per cell (same seed)\n",
        r["stat"]["stat"].as_str().unwrap_or(""),
        r["output"].as_str().unwrap_or(""),
        r["trials"]
    );
    let mut header = format!("  {:>14}", vars[0]);
    if cols.is_empty() {
        header.push_str(&format!("  {:>18}", "value"));
    } else {
        for c in &cols {
            header.push_str(&format!("  {:>18}", format!("{}={c}", vars[1])));
        }
    }
    println!("{header}");
    for (v, row) in r["values"][0]
        .as_array()
        .into_iter()
        .flatten()
        .zip(r["cells"].as_array().into_iter().flatten())
    {
        let cells: String = row
            .as_array()
            .into_iter()
            .flatten()
            .map(|c| format!("  {:>18.4}", c.as_f64().unwrap_or(f64::NAN)))
            .collect();
        println!("  {:>14}{cells}", v.as_f64().unwrap_or(f64::NAN));
    }
    println!(
        "\nbest: {} → {:.4}",
        r["best"],
        r["best_value"].as_f64().unwrap_or(f64::NAN)
    );
    ExitCode::SUCCESS
}

#[derive(clap::Args)]
pub struct TwoDArgs {
    file: PathBuf,
    /// Uncertainty assumptions (held fixed within each inner simulation), comma-separated.
    #[arg(long, value_delimiter = ',', required = true)]
    uncertain: Vec<String>,
    #[arg(long, default_value_t = 50)]
    outer: u64,
    #[arg(long, default_value_t = 1000)]
    inner: u64,
    #[arg(long)]
    seed: Option<u64>,
}

pub fn two_d(a: TwoDArgs, as_json: bool) -> ExitCode {
    let r = match call(
        "two_dimensional_simulation",
        json!({ "path": a.file, "uncertain": a.uncertain, "outer": a.outer, "inner": a.inner, "seed": a.seed, "include_samples": as_json }),
    ) {
        Ok(r) => r,
        Err(c) => return c,
    };
    if as_json {
        println!("{}", serde_json::to_string_pretty(&r).expect("json"));
        return ExitCode::SUCCESS;
    }
    println!(
        "2D simulation · {} outer draws of {:?} · {} inner trials each\n",
        r["outer"], a.uncertain, r["inner"]
    );
    println!(
        "  {:<20}{:>38}{:>38}{:>38}",
        "output",
        "inner mean (P5 / P50 / P95)",
        "inner P5 (P5 / P50 / P95)",
        "inner P95 (P5 / P50 / P95)"
    );
    for o in r["outputs"].as_array().into_iter().flatten() {
        let band = |k: &str| {
            let f = |q: &str| o[k][q].as_f64().unwrap_or(f64::NAN);
            format!("{:.4} / {:.4} / {:.4}", f("p05"), f("p50"), f("p95"))
        };
        println!(
            "  {:<20}{:>38}{:>38}{:>38}",
            o["output"].as_str().unwrap_or(""),
            band("mean"),
            band("inner_p05"),
            band("inner_p95")
        );
    }
    for n in r["notes"].as_array().into_iter().flatten() {
        println!("  note: {}", n.as_str().unwrap_or(""));
    }
    ExitCode::SUCCESS
}

pub fn bootstrap(a: BootstrapArgs, as_json: bool) -> ExitCode {
    let r = match call(
        "bootstrap",
        json!({ "path": a.file, "output": a.output, "method": a.method.replace('-', "_"),
        "samples": a.samples, "confidence": a.confidence, "trials": a.trials, "seed": a.seed }),
    ) {
        Ok(r) => r,
        Err(c) => return c,
    };
    if as_json {
        println!("{}", serde_json::to_string_pretty(&r).expect("json"));
        return ExitCode::SUCCESS;
    }
    println!(
        "{} · {} bootstrap samples ({}) of {} trials · {:.0}% intervals\n",
        r["output"].as_str().unwrap_or(""),
        r["samples"],
        r["method"].as_str().unwrap_or(""),
        r["trials"],
        100.0 * r["confidence"].as_f64().unwrap_or(0.95)
    );
    println!(
        "  {:<8}{:>16}{:>14}{:>16}{:>16}",
        "stat", "estimate", "std error", "lower", "upper"
    );
    for s in r["stats"].as_array().into_iter().flatten() {
        let f = |k: &str| s[k].as_f64().unwrap_or(f64::NAN);
        println!(
            "  {:<8}{:>16.6}{:>14.6}{:>16.6}{:>16.6}",
            s["stat"].as_str().unwrap_or(""),
            f("estimate"),
            f("std_error"),
            f("lower"),
            f("upper")
        );
    }
    ExitCode::SUCCESS
}

#[derive(clap::Args)]
pub struct TreeArgs {
    file: PathBuf,
    /// Trials for payoffs or probabilities that read simulated model values.
    #[arg(long)]
    trials: Option<u64>,
    #[arg(long)]
    seed: Option<u64>,
}

pub fn tree(a: TreeArgs, as_json: bool) -> ExitCode {
    let r = match call(
        "decision_tree",
        json!({ "path": a.file, "trials": a.trials, "seed": a.seed }),
    ) {
        Ok(r) => r,
        Err(c) => return c,
    };
    if as_json {
        println!("{}", serde_json::to_string_pretty(&r).expect("json"));
        return ExitCode::SUCCESS;
    }
    let f = |v: &Value| v.as_f64().unwrap_or(f64::NAN);
    let text = |v: &Value| v.as_str().unwrap_or("").to_string();
    let criterion = match &r["criterion"] {
        Value::String(s) => s.replace('_', " "),
        Value::Object(o) => o
            .iter()
            .map(|(k, v)| {
                let params: Vec<String> = v
                    .as_object()
                    .into_iter()
                    .flatten()
                    .map(|(p, x)| format!("{p} {x}"))
                    .collect();
                format!("{} ({})", k.replace('_', " "), params.join(", "))
            })
            .collect(),
        _ => String::new(),
    };
    let se = r["std_error"]
        .as_f64()
        .map(|s| format!(" ± {s:.4} (Monte Carlo standard error)"))
        .unwrap_or_default();
    println!(
        "decision tree · {criterion} · value {:.4}{se} · expected value {:.4}",
        f(&r["value"]),
        f(&r["expected_value"])
    );
    if let Some(s) = r.get("simulation") {
        println!(
            "simulated {} trials (seed {}); probabilities at their mean, payoffs per trial",
            s["trials"], s["seed"]
        );
    }
    println!("\npolicy:");
    for c in r["policy"].as_array().into_iter().flatten() {
        println!("  {}: {}", text(&c["node"]), text(&c["option"]));
    }
    println!(
        "\n    {:<24}{:<10}{:>14}{:>14}{:>10}",
        "node", "type", "value", "expected", "P(reach)"
    );
    for n in r["nodes"].as_array().into_iter().flatten() {
        let best = n["best"]
            .as_str()
            .map(|b| format!("  → {b}"))
            .unwrap_or_default();
        println!(
            "  {} {:<24}{:<10}{:>14.4}{:>14.4}{:>10.4}{best}",
            if n["optimal_path"].as_bool() == Some(true) {
                '*'
            } else {
                ' '
            },
            text(&n["name"]),
            text(&n["type"]),
            f(&n["value"]),
            f(&n["expected_value"]),
            f(&n["probability"])
        );
    }
    println!("  (* on the optimal path)");
    println!("\nbreak-even probabilities (siblings rescaled proportionally):");
    for s in r["sensitivity"].as_array().into_iter().flatten() {
        println!(
            "  P({} → {}) = {:.4}: policy holds from {:.4} to {:.4}",
            text(&s["node"]),
            text(&s["child"]),
            f(&s["p"]),
            f(&s["stable_from"]),
            f(&s["stable_to"])
        );
        for b in s["break_even"].as_array().into_iter().flatten() {
            let changes: Vec<String> = b["changes"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|c| {
                    let o = |v: &Value| v.as_str().unwrap_or("(not reached)").to_string();
                    format!("{}: {} → {}", text(&c["node"]), o(&c["from"]), o(&c["to"]))
                })
                .collect();
            println!("    at {:.6}: {}", f(&b["p"]), changes.join("; "));
        }
    }
    println!("\nEVPI (outcome known before the first decision):");
    match r["evpi"]["overall"].as_f64() {
        Some(v) => println!("  every chance node (independent): {v:.4}"),
        None => println!("  every chance node: skipped"),
    }
    for e in r["evpi"]["nodes"].as_array().into_iter().flatten() {
        println!("  {:<32}{:>14.4}", text(&e["node"]), f(&e["evpi"]));
    }
    for w in r["warnings"].as_array().into_iter().flatten() {
        println!("warning: {}", text(w));
    }
    ExitCode::SUCCESS
}
