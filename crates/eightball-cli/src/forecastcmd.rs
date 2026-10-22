//! `8ball forecast`: Predictor-style forecasting from a data file.

use std::fmt::Write as _;
use std::path::PathBuf;
use std::process::ExitCode;

use eightball_forecast::{ErrorMeasure, Method, Options, OutlierRule, Validation, forecast};
use serde_json::json;

#[derive(clap::Args)]
pub struct Args {
    /// CSV, TSV, XLSX, ODS or JSON file.
    file: PathBuf,
    /// Time/date column (default: the first column that looks like dates).
    #[arg(long)]
    time: Option<String>,
    /// Value column (default: the first numeric column).
    #[arg(long)]
    value: Option<String>,
    /// Worksheet (spreadsheets only).
    #[arg(long)]
    sheet: Option<String>,
    /// Periods to forecast.
    #[arg(long, default_value_t = 12)]
    horizon: usize,
    /// Methods to try, comma-separated (e.g. holt_winters_additive,single_moving_average).
    #[arg(long, value_delimiter = ',')]
    methods: Vec<String>,
    /// Error measure used to pick the best method.
    #[arg(long, value_enum, default_value = "rmse")]
    measure: MeasureArg,
    /// Validation: in-sample (default), holdout:N, simple-lead:N, weighted-lead:N, rolling:N.
    #[arg(long)]
    validation: Option<String>,
    /// Seasonal period (default: detect).
    #[arg(long)]
    period: Option<usize>,
    /// Clip outliers beyond this many robust standard deviations (e.g. 3).
    #[arg(long)]
    screen: Option<f64>,
    /// Prediction interval coverage.
    #[arg(long, default_value_t = 0.95)]
    interval: f64,
    /// Write the forecast table (label, forecast, lower, upper) to this CSV file.
    #[arg(long)]
    out: Option<PathBuf>,
}

#[derive(Clone, Copy, clap::ValueEnum)]
enum MeasureArg {
    Rmse,
    Mad,
    Mape,
}

fn parse_validation(s: &str) -> Result<Validation, String> {
    let (kind, n) = s.split_once(':').unwrap_or((s, "0"));
    let n: usize = n.parse().map_err(|_| format!("'{n}' is not a count"))?;
    Ok(match kind {
        "in-sample" | "insample" => Validation::InSample,
        "holdout" => Validation::Holdout(n),
        "simple-lead" => Validation::SimpleLead(n),
        "weighted-lead" => Validation::WeightedLead(n),
        "rolling" | "rolling-origin" => Validation::RollingOrigin(n),
        other => return Err(format!("unknown validation '{other}'")),
    })
}

pub fn cmd(a: Args, as_json: bool) -> ExitCode {
    let fail = |m: String| {
        eprintln!("error: {m}");
        ExitCode::from(2)
    };
    let table = match eightball_data::load(&a.file, a.sheet.as_deref()) {
        Ok(t) => t,
        Err(e) => return fail(e.to_string()),
    };
    let series = match eightball_data::series(&table, a.time.as_deref(), a.value.as_deref()) {
        Ok(s) => s,
        Err(e) => return fail(e.to_string()),
    };
    let methods = if a.methods.is_empty() {
        None
    } else {
        match a
            .methods
            .iter()
            .map(|m| serde_json::from_value::<Method>(json!(m)))
            .collect::<Result<Vec<_>, _>>()
        {
            Ok(v) => Some(v),
            Err(_) => return fail(format!("unknown method in {:?}", a.methods)),
        }
    };
    let validation = match a.validation.as_deref().map(parse_validation).transpose() {
        Ok(v) => v.unwrap_or_default(),
        Err(e) => return fail(e),
    };
    let opts = Options {
        horizon: a.horizon,
        methods,
        measure: match a.measure {
            MeasureArg::Rmse => ErrorMeasure::Rmse,
            MeasureArg::Mad => ErrorMeasure::Mad,
            MeasureArg::Mape => ErrorMeasure::Mape,
        },
        validation,
        period: a.period,
        period_hint: series.frequency.season(),
        screen_outliers: a.screen.map(|k| (OutlierRule::MedianMad, k)),
        interval: a.interval,
        ..Options::default()
    };
    let f = match forecast(&series.values, &opts) {
        Ok(f) => f,
        Err(e) => {
            eprintln!("error: {e}");
            return ExitCode::from(1);
        }
    };
    let labels = eightball_data::future_labels(&series.labels, series.frequency, a.horizon);
    if let Some(out) = &a.out {
        let mut csv = format!(
            "{},forecast,lower,upper\n",
            a.time.clone().unwrap_or_else(|| "period".into())
        );
        for (((label, fc), lo), hi) in labels.iter().zip(&f.forecast).zip(&f.lower).zip(&f.upper) {
            let _ = writeln!(csv, "{label},{fc},{lo},{hi}");
        }
        if let Err(e) = std::fs::write(out, csv) {
            return fail(format!("cannot write {}: {e}", out.display()));
        }
    }
    if as_json {
        println!("{}", serde_json::to_string_pretty(&json!({ "series": series.name, "frequency": series.frequency, "labels": labels, "forecast": f })).expect("json"));
        return ExitCode::SUCCESS;
    }
    println!(
        "{} · {} observations · {:?}{}",
        series.name,
        f.history.len(),
        series.frequency,
        f.period
            .map(|m| format!(" · seasonal period {m}"))
            .unwrap_or_else(|| " · no seasonality detected".into())
    );
    if !f.filled.is_empty() || !f.adjusted.is_empty() {
        println!(
            "filled {} missing value(s), adjusted {} outlier(s)",
            f.filled.len(),
            f.adjusted.len()
        );
    }
    println!(
        "\n  {:<30}{:>12}{:>12}{:>10}{:>10}",
        "method", "RMSE", "MAD", "MAPE %", "Theil U"
    );
    for r in &f.ranking {
        let v = &r.validation;
        println!(
            "  {:<30}{:>12.4}{:>12.4}{:>10.2}{:>10.3}",
            r.label, v.rmse, v.mad, v.mape, v.theils_u
        );
    }
    println!(
        "\nbest: {} {}",
        f.best.label,
        serde_json::to_string(&f.best.spec.params).unwrap_or_default()
    );
    println!(
        "\n  {:<12}{:>14}{:>14}{:>14}",
        "period",
        "forecast",
        format!("{:.0}% low", f.interval * 100.0),
        "high"
    );
    for (((label, fc), lo), hi) in labels.iter().zip(&f.forecast).zip(&f.lower).zip(&f.upper) {
        println!("  {label:<12}{fc:>14.4}{lo:>14.4}{hi:>14.4}");
    }
    ExitCode::SUCCESS
}
