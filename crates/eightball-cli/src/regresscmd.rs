//! `8ball regress`: linear or logistic regression on columns of a data file (the MCP
//! `regression` tool).

use std::path::PathBuf;
use std::process::ExitCode;

use serde_json::{Map, Value, json};

#[derive(clap::Args)]
pub struct Args {
    /// Data file (CSV/TSV, Excel/ODS, JSON, Parquet, SQLite).
    file: PathBuf,
    /// Outcome column.
    #[arg(long)]
    y: String,
    /// Predictor columns, comma-separated; text columns are categorical (dummy coded).
    #[arg(long, value_delimiter = ',', required = true)]
    x: Vec<String>,
    /// Binary logistic regression instead of least squares.
    #[arg(long)]
    logistic: bool,
    /// Reference level of a categorical column, COL=LEVEL (repeatable); makes a numeric column
    /// categorical.
    #[arg(long, value_name = "COL=LEVEL")]
    reference: Vec<String>,
    /// Sheet or SQLite table/query.
    #[arg(long)]
    sheet: Option<String>,
}

pub(crate) fn num(v: &Value) -> String {
    v.as_f64().map_or("-".into(), |x| {
        if x != 0.0 && (x.abs() < 1e-4 || x.abs() >= 1e6) {
            format!("{x:.3e}")
        } else {
            format!("{x:.4}")
        }
    })
}

pub fn cmd(a: Args, as_json: bool) -> ExitCode {
    let mut reference = Map::new();
    for r in &a.reference {
        let Some((col, level)) = r.split_once('=') else {
            eprintln!("error: --reference takes COL=LEVEL, got '{r}'");
            return ExitCode::from(2);
        };
        reference.insert(col.into(), json!(level));
    }
    let r = match eightball_mcp::call(
        "regression",
        &json!({ "file": a.file, "y": a.y, "x": a.x, "logistic": a.logistic,
            "reference": reference, "sheet": a.sheet }),
    ) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("error: {e}");
            return ExitCode::from(2);
        }
    };
    if as_json {
        println!("{}", serde_json::to_string_pretty(&r).expect("json"));
        return ExitCode::SUCCESS;
    }
    let logistic = r["model"] == "logistic";
    if logistic {
        println!(
            "Logistic regression of {} = {} (n = {}, {} iterations)",
            r["outcome"].as_str().unwrap_or_default(),
            r["event"].as_str().unwrap_or_default(),
            r["n"],
            r["iterations"]
        );
    } else {
        println!(
            "Linear regression of {} (n = {})",
            r["outcome"].as_str().unwrap_or_default(),
            r["n"]
        );
    }
    let stat = if logistic { "z" } else { "t" };
    println!(
        "  {:<24} {:>11} {:>11} {:>9} {:>11}  95% CI{}",
        "term",
        "estimate",
        "std error",
        stat,
        "p",
        if logistic { "  odds ratio" } else { "" }
    );
    for c in r["coefficients"].as_array().into_iter().flatten() {
        let mut l = format!(
            "  {:<24} {:>11} {:>11} {:>9} {:>11}  [{}, {}]",
            c["term"].as_str().unwrap_or_default(),
            num(&c["estimate"]),
            num(&c["std_error"]),
            num(&c["statistic"]),
            num(&c["p_value"]),
            num(&c["ci_low"]),
            num(&c["ci_high"])
        );
        if logistic {
            l += &format!("  {}", num(&c["odds_ratio"]));
        }
        println!("{l}");
    }
    for rf in r["references"].as_array().into_iter().flatten() {
        println!(
            "  reference level of {}: {}",
            rf["predictor"].as_str().unwrap_or_default(),
            rf["level"].as_str().unwrap_or_default()
        );
    }
    if logistic {
        println!(
            "  log-likelihood = {}, McFadden pseudo-R² = {}, LR test p = {}",
            num(&r["log_likelihood"]),
            num(&r["pseudo_r2"]),
            num(&r["lr_p_value"])
        );
    } else {
        println!(
            "  R² = {}, adjusted R² = {}, F = {} on ({}, {}) df, p = {}, residual SE = {}",
            num(&r["r2"]),
            num(&r["adj_r2"]),
            num(&r["f"]),
            r["df_model"],
            r["df_resid"],
            num(&r["f_p_value"]),
            num(&r["sigma"])
        );
    }
    if r["missing"].as_u64().unwrap_or(0) > 0 {
        println!("  dropped {} row(s) with missing values", r["missing"]);
    }
    let checks = r["checks"].as_array().cloned().unwrap_or_default();
    if !checks.is_empty() {
        println!("residual checks (information only):");
        for c in &checks {
            let mark = if c["passed"].as_bool().unwrap_or(false) {
                "ok"
            } else {
                "!!"
            };
            println!("  [{mark}] {}", c["message"].as_str().unwrap_or_default());
        }
    }
    println!("{}", r["interpretation"].as_str().unwrap_or_default());
    ExitCode::SUCCESS
}
