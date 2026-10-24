//! `8ball discover` (scenario discovery, PRIM) and `8ball voi` (value of information).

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
