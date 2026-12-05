//! `8ball estimate elasticity|lift`: price elasticity and promotion lift from a sales history
//! (the MCP `estimate_elasticity` and `estimate_lift` tools).

use std::path::PathBuf;
use std::process::ExitCode;

use serde_json::{Value, json};

use crate::regresscmd::num;

#[derive(clap::Args)]
pub struct Common {
    /// Sales history (CSV/TSV, Excel/ODS, JSON, Parquet, SQLite), one row per period in time order.
    file: PathBuf,
    /// Units sold column.
    #[arg(long)]
    units: String,
    /// Date column (default: the first column of dates).
    #[arg(long)]
    time: Option<String>,
    /// Seasonal dummies from the dates.
    #[arg(long, value_parser = ["none", "month", "week"], default_value = "none")]
    seasonality: String,
    /// File of holiday dates: a holiday term for the periods that contain one.
    #[arg(long)]
    holidays: Option<PathBuf>,
    /// Sheet or SQLite table/query.
    #[arg(long)]
    sheet: Option<String>,
}

#[derive(clap::Subcommand)]
pub enum Action {
    /// Log-log regression of units on price (plus promotion, seasonality and holiday terms).
    Elasticity {
        #[command(flatten)]
        common: Common,
        /// Price column.
        #[arg(long)]
        price: String,
        /// Promotion flag column (non-zero = promoted).
        #[arg(long)]
        promotion: Option<String>,
        /// Promotion depth column (e.g. 0.2 for 20% off).
        #[arg(long)]
        depth: Option<String>,
    },
    /// Lift of each promotion over a baseline fitted to unpromoted periods, and the dip after.
    Lift {
        #[command(flatten)]
        common: Common,
        /// Promotion flag column (non-zero = promoted).
        #[arg(long)]
        promotion: String,
        /// Periods after each promotion measured as the post-promotion dip.
        #[arg(long, default_value_t = 0)]
        dip_periods: u32,
        /// Leave the linear trend out of the baseline.
        #[arg(long)]
        no_trend: bool,
    },
}

fn args(c: &Common) -> serde_json::Map<String, Value> {
    let mut a = serde_json::Map::new();
    a.insert("file".into(), json!(c.file));
    a.insert("units".into(), json!(c.units));
    a.insert("seasonality".into(), json!(c.seasonality));
    for (k, v) in [
        ("time", c.time.as_ref().map(|t| json!(t))),
        ("holidays", c.holidays.as_ref().map(|h| json!(h))),
        ("sheet", c.sheet.as_ref().map(|s| json!(s))),
    ] {
        if let Some(v) = v {
            a.insert(k.into(), v);
        }
    }
    a
}

fn pct(v: &Value) -> String {
    v.as_f64()
        .map_or("-".into(), |x| format!("{:+.1}%", 100.0 * x))
}

pub fn cmd(action: Action, as_json: bool) -> ExitCode {
    let (tool, a) = match &action {
        Action::Elasticity {
            common,
            price,
            promotion,
            depth,
        } => {
            let mut a = args(common);
            a.insert("price".into(), json!(price));
            if let Some(p) = promotion {
                a.insert("promotion".into(), json!(p));
            }
            if let Some(d) = depth {
                a.insert("depth".into(), json!(d));
            }
            ("estimate_elasticity", a)
        }
        Action::Lift {
            common,
            promotion,
            dip_periods,
            no_trend,
        } => {
            let mut a = args(common);
            a.insert("promotion".into(), json!(promotion));
            a.insert("dip_periods".into(), json!(dip_periods));
            a.insert("trend".into(), json!(!no_trend));
            ("estimate_lift", a)
        }
    };
    let r = match eightball_mcp::call(tool, &Value::Object(a)) {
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
    let fit = if tool == "estimate_elasticity" {
        let e = &r["elasticity"];
        println!(
            "Price elasticity = {} (SE {}, 95% CI [{}, {}], p = {}), n = {}",
            num(&e["estimate"]),
            num(&e["std_error"]),
            num(&e["ci_low"]),
            num(&e["ci_high"]),
            num(&e["p_value"]),
            r["n"]
        );
        &r["regression"]
    } else {
        println!(
            "  {:<12} {:<12} {:>7} {:>11} {:>11} {:>8} {:>8}",
            "start", "end", "periods", "units", "baseline", "lift", "dip"
        );
        for p in r["promotions"].as_array().into_iter().flatten() {
            println!(
                "  {:<12} {:<12} {:>7} {:>11.0} {:>11.0} {:>8} {:>8}",
                p["start"].as_str().unwrap_or_default(),
                p["end"].as_str().unwrap_or_default(),
                p["periods"].as_u64().unwrap_or(0),
                p["units"].as_f64().unwrap_or(f64::NAN),
                p["baseline"].as_f64().unwrap_or(f64::NAN),
                pct(&p["lift"]),
                pct(&p["dip"])
            );
        }
        for (label, key) in [
            ("Average lift", "average_lift"),
            ("Average dip", "average_dip"),
        ] {
            let a = &r[key];
            if a.is_object() {
                println!(
                    "{label} = {} (SE {}, 95% CI [{}, {}], {} promotions)",
                    pct(&a["estimate"]),
                    pct(&a["std_error"]).trim_start_matches('+'),
                    pct(&a["ci_low"]),
                    pct(&a["ci_high"]),
                    a["n"]
                );
            }
        }
        println!(
            "Baseline fitted to {} unpromoted period(s):",
            r["baseline_periods"]
        );
        &r["baseline"]
    };
    for c in fit["coefficients"].as_array().into_iter().flatten() {
        println!(
            "  {:<16} {:>11} {:>11}  [{}, {}]",
            c["term"].as_str().unwrap_or_default(),
            num(&c["estimate"]),
            num(&c["std_error"]),
            num(&c["ci_low"]),
            num(&c["ci_high"])
        );
    }
    println!(
        "  R² = {}, adjusted R² = {}, residual SE = {}",
        num(&fit["r2"]),
        num(&fit["adj_r2"]),
        num(&fit["sigma"])
    );
    if r["missing"].as_u64().unwrap_or(0) > 0 {
        println!("  dropped {} row(s) with missing values", r["missing"]);
    }
    println!("{}", r["interpretation"].as_str().unwrap_or_default());
    ExitCode::SUCCESS
}
