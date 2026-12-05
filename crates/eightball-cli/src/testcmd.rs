//! `8ball test`: hypothesis tests on columns of a data file (the MCP `statistical_test` tool).

use std::path::PathBuf;
use std::process::ExitCode;

use serde_json::{Value, json};

#[derive(clap::Args)]
pub struct Args {
    /// Data file (CSV/TSV, Excel/ODS, JSON, Parquet, SQLite).
    file: PathBuf,
    /// Test to run; tukey and dunn add pairwise comparisons to anova and kruskal.
    #[arg(long, value_parser = ["t", "paired_t", "one_sample_t", "mann_whitney", "wilcoxon",
        "anova", "kruskal", "tukey", "dunn", "chi_square", "pearson", "spearman", "kendall"])]
    kind: String,
    /// Numeric column (categorical for chi_square).
    #[arg(long)]
    value: String,
    /// Grouping column (second categorical column for chi_square).
    #[arg(long)]
    group: Option<String>,
    /// Second column: paired measurement, correlation partner, or second sample of t/mann_whitney.
    #[arg(long)]
    value2: Option<String>,
    /// Hypothesised mean/location for one-sample tests.
    #[arg(long, default_value_t = 0.0, allow_hyphen_values = true)]
    mu: f64,
    /// Student's t-test (equal variances) instead of Welch's.
    #[arg(long)]
    equal_var: bool,
    /// One-sided tests: less (or greater) means the first sample, the paired difference or
    /// the correlation is smaller (larger).
    #[arg(long, default_value = "two_sided", value_parser = ["two_sided", "less", "greater"])]
    alternative: String,
    /// Adjustment of Dunn's pairwise p-values.
    #[arg(long, default_value = "holm", value_parser = ["holm", "bonferroni"])]
    p_adjust: String,
    /// Sheet or SQLite table/query.
    #[arg(long)]
    sheet: Option<String>,
}

fn num(v: &Value) -> String {
    v.as_f64().map_or("-".into(), |x| {
        if x.fract() == 0.0 && x.abs() < 1e15 {
            format!("{x:.0}")
        } else if x.abs() < 1e-4 {
            format!("{x:.3e}")
        } else {
            format!("{x:.4}")
        }
    })
}

pub fn cmd(a: Args, as_json: bool) -> ExitCode {
    let r = match eightball_mcp::call(
        "statistical_test",
        &json!({ "file": a.file, "kind": a.kind, "value": a.value, "group": a.group,
            "value2": a.value2, "mu": a.mu, "equal_var": a.equal_var, "alternative": a.alternative,
            "p_adjust": a.p_adjust, "sheet": a.sheet }),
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
    println!("{}", r["test"].as_str().unwrap_or_default());
    let mut line = format!(
        "  {} = {}",
        r["statistic_name"].as_str().unwrap_or_default(),
        num(&r["statistic"])
    );
    match (r.get("df"), r.get("df2")) {
        (Some(d1), Some(d2)) => line += &format!(", df = ({}, {})", num(d1), num(d2)),
        (Some(d1), None) => line += &format!(", df = {}", num(d1)),
        _ => {}
    }
    line += &format!(", p = {}", num(&r["p_value"]));
    if let Some(m) = r["method"].as_str() {
        line += &format!(" ({m})");
    }
    println!("{line}");
    println!(
        "  {} = {} ({})",
        r["effect_size_name"].as_str().unwrap_or_default(),
        num(&r["effect_size"]),
        r["effect_magnitude"].as_str().unwrap_or_default()
    );
    if r["alternative"] != "two_sided" {
        println!(
            "  one-sided: {}",
            r["alternative"].as_str().unwrap_or_default()
        );
    }
    for s in r["samples"].as_array().into_iter().flatten() {
        let mut l = format!(
            "  {}: n = {}",
            s["name"].as_str().unwrap_or_default(),
            s["n"]
        );
        if s.get("mean").is_some() {
            l += &format!(
                ", mean = {}, sd = {}, median = {}",
                num(&s["mean"]),
                num(&s["sd"]),
                num(&s["median"])
            );
        }
        println!("{l}");
    }
    if let Some(pairs) = r["pairwise"].as_array() {
        println!("pairwise comparisons (family-wise p):");
        for c in pairs {
            let mut l = format!(
                "  {} vs {}: difference = {}, p = {}",
                c["a"].as_str().unwrap_or_default(),
                c["b"].as_str().unwrap_or_default(),
                num(&c["difference"]),
                num(&c["p_value"])
            );
            if c.get("ci_low").is_some() {
                l += &format!(", 95% CI [{}, {}]", num(&c["ci_low"]), num(&c["ci_high"]));
            }
            if c["significant"].as_bool().unwrap_or(false) {
                l += " *";
            }
            println!("{l}");
        }
    }
    if r["missing"].as_u64().unwrap_or(0) > 0 {
        println!("  dropped {} row(s) with missing values", r["missing"]);
    }
    let checks = r["checks"].as_array().cloned().unwrap_or_default();
    if !checks.is_empty() {
        println!("assumption checks (information only):");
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
