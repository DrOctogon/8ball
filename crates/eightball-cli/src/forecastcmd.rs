//! `8ball forecast`: Predictor-style forecasting from a data file.

use std::fmt::Write as _;
use std::path::PathBuf;
use std::process::ExitCode;

use eightball_forecast::{ErrorMeasure, Method, Options, OutlierRule, Validation, forecast};
use serde_json::json;

#[derive(clap::Args)]
pub struct Args {
    /// CSV, TSV, XLSX, ODS, JSON, Parquet or SQLite file.
    file: PathBuf,
    /// Time/date column (default: the first column that looks like dates).
    #[arg(long)]
    time: Option<String>,
    /// Value column (default: the first numeric column). A comma-separated list forecasts
    /// each column (batch).
    #[arg(long)]
    value: Option<String>,
    /// Forecast every numeric column except the time column and regressors (batch).
    #[arg(long, conflicts_with = "value")]
    all: bool,
    /// Long-format data: column that identifies the series (one row per series and period).
    /// Each series is forecast separately, in parallel, with its own best method.
    #[arg(long, conflicts_with = "all")]
    id: Option<String>,
    /// Worksheet (spreadsheets), or table / SELECT query (SQLite).
    #[arg(long)]
    sheet: Option<String>,
    /// Periods to forecast.
    #[arg(long, default_value_t = 12)]
    horizon: usize,
    /// Methods to try, comma-separated (e.g. holt_winters_additive,single_moving_average).
    #[arg(long, value_delimiter = ',')]
    methods: Vec<String>,
    /// Foundation model for `chronos_bolt`: chronos-bolt-tiny (default), chronos-bolt-small or
    /// chronos-2-small. Chronos-2 takes --regressor columns as known-future covariates: their
    /// values in the rows after the last target value must cover the horizon (at most 672).
    #[arg(long, default_value = "chronos-bolt-tiny", value_parser = crate::modelscmd::variant)]
    chronos_model: eightball_tsfm::ChronosModel,
    /// Error measure used to pick the best method.
    #[arg(long, value_enum, default_value = "rmse")]
    measure: MeasureArg,
    /// Validation: in-sample (default), holdout:N, simple-lead:N, weighted-lead:N, rolling:N.
    #[arg(long, conflicts_with = "backtest_length")]
    validation: Option<String>,
    #[command(flatten)]
    rolling: Box<RollingArgs>,
    /// Seasonal period (default: detect).
    #[arg(long)]
    period: Option<usize>,
    /// Clip outliers beyond this many robust standard deviations (e.g. 3).
    #[arg(long)]
    screen: Option<f64>,
    /// Fixed ARIMA orders "p,d,q" or "p,d,q,P,D,Q" (implies --methods arima; with --methods
    /// regression_arima, the order of its errors).
    #[arg(long)]
    arima: Option<String>,
    /// Include a mean/drift term in the fixed ARIMA model.
    #[arg(long)]
    arima_constant: bool,
    /// Automatic ARIMA selection: `exact` refits the two CSS-best candidates by exact maximum
    /// likelihood; `fast` refits only the best (panels report how often that changes the order
    /// on a sample).
    #[arg(long, value_enum, default_value = "exact", conflicts_with = "arima")]
    arima_search: ArimaSearchArg,
    /// Regressor column for multiple linear regression or `--methods regression_arima`, optionally lagged: NAME or NAME:LAG
    /// (repeatable).
    #[arg(long = "regressor", value_name = "NAME[:LAG]")]
    regressors: Vec<String>,
    /// Regression variable selection.
    #[arg(long, value_enum, default_value = "standard")]
    regression: SelectionArg,
    /// Fit the regression through the origin.
    #[arg(long)]
    no_constant: bool,
    /// Known event: NAME=START[,duration=N][,every=N][,dates=D1;D2] where START and dates are
    /// time labels (e.g. 2024-11) or 1-based period numbers (repeatable).
    #[arg(long = "event", value_name = "NAME=START[,…]")]
    events: Vec<String>,
    /// File of event dates, e.g. from `8ball fetch holidays`: each dated row is an occurrence
    /// of one event named after the file, in the period that contains the date (daily data:
    /// that date); dates outside the history and horizon are ignored (repeatable).
    #[arg(long = "events-from", value_name = "FILE")]
    events_from: Vec<PathBuf>,
    /// Prediction interval coverage.
    #[arg(long, default_value_t = 0.95)]
    interval: f64,
    /// Write the forecast table (label, forecast, lower, upper) to this CSV file.
    #[arg(long)]
    out: Option<PathBuf>,
}

#[derive(clap::Args)]
struct RollingArgs {
    /// Tail periods for expanding-window refits, scored at each lead through --horizon.
    #[arg(long)]
    backtest_length: Option<usize>,
    /// Periods between rolling origins (default: 1); requires --backtest-length.
    #[arg(long, requires = "backtest_length")]
    stride: Option<usize>,
}

#[derive(Clone, Copy, clap::ValueEnum)]
enum SelectionArg {
    Standard,
    Forward,
    Iterative,
}

#[derive(Clone, Copy, clap::ValueEnum)]
enum ArimaSearchArg {
    Exact,
    Fast,
}

#[derive(Clone, Copy, clap::ValueEnum)]
enum MeasureArg {
    Rmse,
    Mad,
    Mape,
    Mase,
    Crps,
    Wape,
    Smape,
}

fn parse_event(s: &str) -> Result<eightball_model::EventSpec, String> {
    use eightball_model::PeriodRef;
    let period = |v: &str| match v.trim().parse::<u32>() {
        Ok(n) => PeriodRef::Number(n),
        Err(_) => PeriodRef::Label(v.trim().to_string()),
    };
    let mut parts = s.split(',');
    let head = parts.next().unwrap_or_default();
    let (name, start) = head
        .split_once('=')
        .ok_or_else(|| format!("--event expects NAME=START (got '{s}')"))?;
    let mut e = eightball_model::EventSpec {
        name: name.trim().to_string(),
        start: period(start),
        duration: 1,
        every: None,
        dates: vec![],
    };
    for p in parts {
        let (k, v) = p
            .split_once('=')
            .ok_or_else(|| format!("--event: '{p}' is not key=value"))?;
        let num = || {
            v.trim()
                .parse::<u32>()
                .map_err(|_| format!("--event: '{v}' is not a number"))
        };
        match k.trim() {
            "duration" => e.duration = num()?,
            "every" => e.every = Some(num()?),
            "dates" => e.dates = v.split(';').map(period).collect(),
            other => return Err(format!("--event: unknown setting '{other}'")),
        }
    }
    Ok(e)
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
    let batch: Vec<String> = match (&a.value, a.all) {
        (Some(v), _) if v.contains(',') => v.split(',').map(|c| c.trim().to_string()).collect(),
        (_, true) => {
            let time = eightball_data::series(&table, a.time.as_deref(), None)
                .ok()
                .and_then(|s| s.time);
            let regs: Vec<&str> = a
                .regressors
                .iter()
                .map(|r| r.split(':').next().unwrap_or(r))
                .collect();
            table
                .columns
                .iter()
                .filter(|c| {
                    c.numeric_share() > 0.9
                        && Some(&c.name) != time.as_ref()
                        && !regs.contains(&c.name.as_str())
                })
                .map(|c| c.name.clone())
                .collect()
        }
        _ => vec![],
    };
    let panel = match &a.id {
        Some(id) => {
            if !batch.is_empty()
                || !a.regressors.is_empty()
                || !a.events.is_empty()
                || !a.events_from.is_empty()
            {
                return fail(
                    "--id cannot be combined with a list of --value columns, --regressor, --event or --events-from"
                        .into(),
                );
            }
            match eightball_data::panel(&table, id, a.time.as_deref(), a.value.as_deref()) {
                Ok(p) if !p.is_empty() => Some(p),
                Ok(_) => return fail("the file has no rows".into()),
                Err(e) => return fail(e.to_string()),
            }
        }
        None => None,
    };
    let first_value = batch.first().cloned().or_else(|| a.value.clone());
    let series = match &panel {
        Some(p) => p[0].clone(),
        None => match eightball_data::series(&table, a.time.as_deref(), first_value.as_deref()) {
            Ok(s) => s,
            Err(e) => return fail(e.to_string()),
        },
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
    let arima = match a.arima.as_deref().map(|s| {
        let v: Result<Vec<usize>, _> = s.split(',').map(|x| x.trim().parse::<usize>()).collect();
        match v {
            Ok(v) if v.len() == 3 || v.len() == 6 => Ok(eightball_forecast::arima::Order {
                p: v[0],
                d: v[1],
                q: v[2],
                sp: *v.get(3).unwrap_or(&0),
                sd: *v.get(4).unwrap_or(&0),
                sq: *v.get(5).unwrap_or(&0),
                m: 0,
                constant: a.arima_constant,
            }),
            _ => Err(format!("--arima expects p,d,q or p,d,q,P,D,Q (got '{s}')")),
        }
    }) {
        Some(Ok(o)) => Some(o),
        Some(Err(e)) => return fail(e),
        None => None,
    };
    let methods = if arima.is_some() && methods.is_none() {
        Some(vec![Method::Arima])
    } else {
        methods
    };
    let mut regressors = Vec::new();
    for spec in &a.regressors {
        let (name, lag) = match spec.rsplit_once(':') {
            Some((n, l)) if l.parse::<usize>().is_ok() => (n, l.parse().unwrap_or(0)),
            _ => (spec.as_str(), 0),
        };
        match table.column(name) {
            Ok(c) => regressors.push(eightball_forecast::RegressorInput {
                name: name.to_string(),
                values: c.numbers(),
                lag,
            }),
            Err(e) => return fail(e.to_string()),
        }
    }
    let regression = eightball_forecast::regression::Settings {
        selection: match a.regression {
            SelectionArg::Standard => eightball_forecast::regression::Selection::Standard,
            SelectionArg::Forward => eightball_forecast::regression::Selection::Forward,
            SelectionArg::Iterative => eightball_forecast::regression::Selection::Iterative,
        },
        constant: !a.no_constant,
        ..Default::default()
    };
    let event_specs = match a
        .events
        .iter()
        .map(|e| parse_event(e))
        .collect::<Result<Vec<_>, _>>()
    {
        Ok(v) => v,
        Err(e) => return fail(e),
    };
    let mut events = match eightball_sim::forecasting::resolve_events(&event_specs, &series) {
        Ok(v) => v,
        Err(e) => return fail(e),
    };
    for path in &a.events_from {
        let name = path
            .file_stem()
            .map_or("events".into(), |s| s.to_string_lossy().into_owned());
        let event = eightball_data::load(path, None)
            .map_err(|e| e.to_string())
            .and_then(|t| eightball_sim::forecasting::event_dates(&t, None, None))
            .and_then(|dates| {
                eightball_sim::forecasting::date_event(&name, &dates, &series, a.horizon)
            });
        match event {
            Ok(e) => events.extend(e),
            Err(e) => return fail(format!("--events-from {}: {e}", path.display())),
        }
    }
    let validation = match a.rolling.backtest_length {
        Some(backtest_length) => Validation::RollingWindows {
            backtest_length,
            stride: a.rolling.stride.unwrap_or(1),
        },
        None => match a.validation.as_deref().map(parse_validation).transpose() {
            Ok(v) => v.unwrap_or_default(),
            Err(e) => return fail(e),
        },
    };
    let opts = Options {
        horizon: a.horizon,
        methods,
        measure: match a.measure {
            MeasureArg::Rmse => ErrorMeasure::Rmse,
            MeasureArg::Mad => ErrorMeasure::Mad,
            MeasureArg::Mape => ErrorMeasure::Mape,
            MeasureArg::Mase => ErrorMeasure::Mase,
            MeasureArg::Crps => ErrorMeasure::Crps,
            MeasureArg::Wape => ErrorMeasure::Wape,
            MeasureArg::Smape => ErrorMeasure::Smape,
        },
        validation,
        period: a.period,
        period_hint: if panel.is_some() {
            None
        } else {
            series.frequency.season()
        },
        screen_outliers: a.screen.map(|k| (OutlierRule::MedianMad, k)),
        interval: a.interval,
        arima,
        arima_search: match a.arima_search {
            ArimaSearchArg::Exact => eightball_forecast::arima::Search::Exact,
            ArimaSearchArg::Fast => eightball_forecast::arima::Search::Fast,
        },
        regressors,
        regression,
        events,
        chronos_model: a.chronos_model,
        ..Options::default()
    };
    if let Some(p) = &panel {
        return panel_cmd(&a, p, &opts, as_json);
    }
    if !batch.is_empty() {
        return batch_cmd(&a, &table, &batch, &opts, as_json);
    }
    let f = match forecast(&series.values, &opts) {
        Ok(f) => f,
        Err(e) => {
            eprintln!("error: {e}");
            return ExitCode::from(1);
        }
    };
    // Chronos-2 covariate runs end the history at the last target value.
    let labels = eightball_data::future_labels(
        &series.labels[..f.history.len()],
        series.frequency,
        a.horizon,
    );
    if let Some(out) = &a.out {
        let mut csv = format!(
            "{},forecast,lower,upper{}\n",
            a.time.clone().unwrap_or_else(|| "period".into()),
            if f.volatility.is_some() {
                ",volatility"
            } else {
                ""
            }
        );
        for (k, (((label, fc), lo), hi)) in labels
            .iter()
            .zip(&f.forecast)
            .zip(&f.lower)
            .zip(&f.upper)
            .enumerate()
        {
            let vol = f
                .volatility
                .as_ref()
                .map_or(String::new(), |v| format!(",{}", v[k]));
            let _ = writeln!(csv, "{label},{fc},{lo},{hi}{vol}");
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
        "\n  {:<34}{:>12}{:>12}{:>10}{:>9}{:>9}{:>12}{:>9}{:>9}",
        "method", "RMSE", "MAD", "MAPE %", "MASE", "Theil U", "CRPS", "WAPE %", "sMAPE %"
    );
    for r in &f.ranking {
        let v = &r.validation;
        println!(
            "  {:<34}{:>12.4}{:>12.4}{:>10.2}{:>9.3}{:>9.3}{:>12.4}{:>9.2}{:>9.2}",
            r.label, v.rmse, v.mad, v.mape, v.mase, v.theils_u, v.crps, v.wape, v.smape
        );
    }
    for q in &f.quality {
        println!("  data {:?}: {}", q.severity, q.message);
    }
    if let Some(d) = &f.demand {
        println!(
            "  demand class {:?} · ADI {:.2} · CV² {:.2} · zero share {:.0}%",
            d.class,
            d.adi,
            d.cv2,
            100.0 * d.zero_share
        );
    }
    if let Some(bt) = &f.backtest {
        println!(
            "\nrolling windows: {} origins · horizon {} · stride {}",
            bt.folds.len(),
            bt.horizon,
            bt.stride
        );
        for method in &bt.methods {
            println!(
                "  {} · pooled score {:.4}",
                method.method.label(),
                method.score
            );
            for lead in &method.per_horizon {
                let m = &lead.metrics;
                println!(
                    "    lead {} · n {} · RMSE {:.4} · MAD {:.4} · WAPE {:.2}%",
                    lead.horizon, m.n, m.rmse, m.mad, m.wape
                );
            }
        }
    }
    if let Some(c) = &f.calibration {
        println!(
            "\ninterval source: {} (fewest backtest errors per lead: {})",
            c.interval_method, c.min_windows
        );
        for cov in &c.coverage {
            let pct =
                |v: Option<f64>| v.map_or("n/a".to_string(), |v| format!("{:.1}%", 100.0 * v));
            println!(
                "  backtest coverage of {:.0}% intervals · model {} (n {}) · conformal {} (n {})",
                100.0 * cov.level,
                pct(cov.model),
                cov.model_n,
                pct(cov.conformal),
                cov.conformal_n
            );
        }
        if let Some(n) = &c.note {
            println!("  {n}");
        }
    }
    if let Some(a) = &f.aggregate_coverage {
        let pct = |v: Option<f64>| v.map_or("n/a".to_string(), |v| format!("{:.1}%", 100.0 * v));
        println!(
            "  backtest coverage of {:.0}% {} intervals over each window · sum {} · mean {} (windows {})",
            100.0 * a.level,
            a.interval_method,
            pct(a.sum),
            pct(a.mean),
            a.windows
        );
    }
    if let Some(l) = &f.ensemble {
        let names: Vec<&str> = l.members.iter().map(|m| m.label()).collect();
        println!(
            "\nlearned ensemble ({} fit / {} test folds): {} · score {:.4} vs best single {:.4}, equal weights {:.4}",
            l.fit_folds, l.test_folds, l.reason, l.score, l.best_single_score, l.equal_weight_score
        );
        for (k, w) in l.weights.iter().enumerate() {
            let parts: Vec<String> = names
                .iter()
                .zip(w)
                .map(|(n, w)| format!("{n} {w:.3}"))
                .collect();
            println!("  lead {} weights: {}", k + 1, parts.join(", "));
        }
    }
    let params = match &f.best.spec.params.arima {
        Some(m) => format!(
            "ar {:?} ma {:?} sar {:?} sma {:?} mean {:.4} sigma2 {:.4} AICc {:.2}",
            m.ar, m.ma, m.sar, m.sma, m.mean, m.sigma2, m.aicc
        ),
        None if matches!(f.best.method, Method::Regression | Method::RegressionArima) => {
            String::new()
        }
        None => serde_json::to_string(&f.best.spec.params).unwrap_or_default(),
    };
    println!("\nbest: {} {params}", f.best.label);
    for e in &f.events {
        let eff: Vec<String> = e
            .effect
            .iter()
            .zip(&e.relative)
            .map(|(a, r)| format!("{a:+.4} ({:+.1}%)", 100.0 * r))
            .collect();
        println!(
            "  event {}: {} past occurrence(s), effect per period {}{}",
            e.name,
            e.historical_occurrences,
            eff.join(", "),
            if e.future_periods.is_empty() {
                String::new()
            } else {
                format!(
                    ", recurs in forecast periods {:?}",
                    e.future_periods.iter().map(|k| k + 1).collect::<Vec<_>>()
                )
            }
        );
    }
    for n in &f.notes {
        println!("  note: {n}");
    }
    if let Some(r) = &f.regression {
        let fit = &r.fit;
        println!(
            "\n  regression: R² {:.4} · adjusted {:.4} · F {:.2} (p {:.3e}) · σ {:.4} · DW {:.3} · n {}",
            fit.r2, fit.adj_r2, fit.f, fit.f_p, fit.sigma, fit.durbin_watson, fit.n
        );
        println!(
            "  {:<24}{:>14}{:>12}{:>9}{:>11}{:>8}",
            "term", "coefficient", "std err", "t", "p", "VIF"
        );
        for c in &fit.coefficients {
            println!(
                "  {:<24}{:>14.4}{:>12.4}{:>9.2}{:>11.3e}{:>8}",
                c.term,
                c.value,
                c.std_error,
                c.t,
                c.p,
                c.vif.map(|v| format!("{v:.2}")).unwrap_or_default()
            );
        }
        if !fit.excluded.is_empty() {
            println!(
                "  left out by stepwise selection: {}",
                fit.excluded.join(", ")
            );
        }
        for i in &r.inputs {
            println!("  {} forecast with {}", i.name, i.method);
        }
    }
    if let Some(r) = &f.regression_arima {
        let m = &r.arima;
        println!(
            "\n  errors: {} · ar {:.4?} ma {:.4?} sar {:.4?} sma {:.4?} mean {:.4} · sigma2 {:.4} · log-likelihood {:.2} · AICc {:.2}",
            f.best.label, m.ar, m.ma, m.sar, m.sma, m.mean, m.sigma2, m.loglik, m.aicc
        );
        println!(
            "  {:<24}{:>14}{:>12}{:>9}{:>11}",
            "term", "coefficient", "std err", "z", "p"
        );
        for c in &r.coefficients {
            println!(
                "  {:<24}{:>14.4}{:>12.4}{:>9.2}{:>11.3e}",
                c.term, c.value, c.std_error, c.t, c.p
            );
        }
        for i in &r.inputs {
            println!("  {} forecast with {}", i.name, i.method);
        }
    }
    println!(
        "\n  {:<12}{:>14}{:>14}{:>14}{}",
        "period",
        "forecast",
        format!("{:.0}% low", f.interval * 100.0),
        "high",
        if f.volatility.is_some() {
            format!("{:>14}", "volatility")
        } else {
            String::new()
        }
    );
    for (k, (((label, fc), lo), hi)) in labels
        .iter()
        .zip(&f.forecast)
        .zip(&f.lower)
        .zip(&f.upper)
        .enumerate()
    {
        let vol = f
            .volatility
            .as_ref()
            .map_or(String::new(), |v| format!("{:>14.4}", v[k]));
        println!("  {label:<12}{fc:>14.4}{lo:>14.4}{hi:>14.4}{vol}");
    }
    ExitCode::SUCCESS
}

type SeriesResult = Result<(eightball_data::Series, eightball_forecast::Forecast), String>;

/// Forecast several columns with the same settings (in parallel).
fn batch_cmd(
    a: &Args,
    table: &eightball_data::Table,
    columns: &[String],
    opts: &Options,
    as_json: bool,
) -> ExitCode {
    use rayon::prelude::*;
    let results: Vec<(String, SeriesResult)> = columns
        .par_iter()
        .map(|c| {
            let r = eightball_data::series(table, a.time.as_deref(), Some(c))
                .map_err(|e| e.to_string())
                .and_then(|s| {
                    forecast(&s.values, opts)
                        .map(|f| (s, f))
                        .map_err(|e| e.to_string())
                });
            (c.clone(), r)
        })
        .collect();
    let labels = results
        .iter()
        .find_map(|(_, r)| r.as_ref().ok())
        .map(|(s, f)| {
            eightball_data::future_labels(&s.labels[..f.history.len()], s.frequency, opts.horizon)
        })
        .unwrap_or_default();
    let failed = results.iter().filter(|(_, r)| r.is_err()).count();
    if let Some(out) = &a.out {
        let mut csv = results
            .iter()
            .find_map(|(_, r)| r.as_ref().ok().and_then(|(s, _)| s.time.clone()))
            .unwrap_or_else(|| "period".into());
        for (c, r) in &results {
            if r.is_ok() {
                let _ = write!(csv, ",{c},{c}_lower,{c}_upper");
            }
        }
        csv.push('\n');
        for (k, label) in labels.iter().enumerate() {
            csv.push_str(label);
            for (_, r) in &results {
                if let Ok((_, f)) = r {
                    let _ = write!(csv, ",{},{},{}", f.forecast[k], f.lower[k], f.upper[k]);
                }
            }
            csv.push('\n');
        }
        if let Err(e) = std::fs::write(out, csv) {
            eprintln!("error: cannot write {}: {e}", out.display());
            return ExitCode::from(2);
        }
    }
    if as_json {
        let items: Vec<serde_json::Value> = results
            .iter()
            .map(|(c, r)| match r {
                Ok((s, f)) => json!({ "series": c, "frequency": s.frequency, "forecast": f }),
                Err(e) => json!({ "series": c, "error": e }),
            })
            .collect();
        println!(
            "{}",
            serde_json::to_string_pretty(&json!({ "labels": labels, "results": items }))
                .expect("json")
        );
    } else {
        println!(
            "{} series · horizon {} · ranked by {:?}\n",
            results.len(),
            opts.horizon,
            opts.measure
        );
        println!(
            "  {:<24}{:<36}{:>12}{:>10}{:>16}",
            "series", "best method", "score", "MAPE %", "forecast total"
        );
        for (c, r) in &results {
            match r {
                Ok((_, f)) => println!(
                    "  {:<24}{:<36}{:>12.4}{:>10.2}{:>16.4}",
                    c,
                    f.best.label,
                    f.best.score,
                    f.best.validation.mape,
                    f.forecast.iter().sum::<f64>()
                ),
                Err(e) => println!("  {c:<24}error: {e}"),
            }
        }
    }
    if failed > 0 {
        ExitCode::from(1)
    } else {
        ExitCode::SUCCESS
    }
}

/// Preserve literal identifiers without letting spreadsheet applications evaluate them.
fn csv_text(value: &str) -> Result<String, String> {
    if value.trim_start().starts_with(['=', '+', '-', '@'])
        && !value.parse::<f64>().is_ok_and(f64::is_finite)
    {
        return Err("CSV text begins with a spreadsheet formula marker".into());
    }
    Ok(if value.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", value.replace('"', "\"\""))
    } else {
        value.to_string()
    })
}

fn panel_csv(
    id: &str,
    time: &str,
    entries: &[eightball_forecast::panel::PanelEntry],
    labels: &[Vec<String>],
) -> Result<String, String> {
    let mut csv = format!(
        "{},{},forecast,lower,upper\n",
        csv_text(id)?,
        csv_text(time)?
    );
    for (e, labels) in entries.iter().zip(labels) {
        if let Some(f) = &e.forecast {
            let id = csv_text(&e.id)?;
            for (((l, fc), lo), hi) in labels.iter().zip(&f.forecast).zip(&f.lower).zip(&f.upper) {
                let _ = writeln!(csv, "{id},{},{fc},{lo},{hi}", csv_text(l)?);
            }
        }
    }
    Ok(csv)
}

/// Long-format panel: one forecast per id, in parallel, plus a pooled summary.
fn panel_cmd(
    a: &Args,
    series: &[eightball_data::Series],
    opts: &Options,
    as_json: bool,
) -> ExitCode {
    use eightball_forecast::panel::{PanelInput, forecast_panel};
    let inputs: Vec<PanelInput> = series
        .iter()
        .map(|s| PanelInput {
            id: &s.name,
            values: &s.values,
            period_hint: s.frequency.season(),
        })
        .collect();
    let panel = match forecast_panel(&inputs, opts) {
        Ok(p) => p,
        Err(e) => {
            eprintln!("error: {e}");
            return ExitCode::from(2);
        }
    };
    let labels: Vec<Vec<String>> = series
        .iter()
        .map(|s| eightball_data::future_labels(&s.labels, s.frequency, opts.horizon))
        .collect();
    if let Some(out) = &a.out {
        let time = series[0].time.clone().unwrap_or_else(|| "period".into());
        let id = a.id.as_deref().unwrap_or("id");
        let csv = match panel_csv(id, &time, &panel.entries, &labels) {
            Ok(csv) => csv,
            Err(e) => {
                eprintln!("error: {e}; use --json without --out to preserve the original text");
                return ExitCode::from(2);
            }
        };
        if let Err(e) = std::fs::write(out, csv) {
            eprintln!("error: cannot write {}: {e}", out.display());
            return ExitCode::from(2);
        }
    }
    let s = &panel.summary;
    if as_json {
        let entries: Vec<serde_json::Value> = panel
            .entries
            .iter()
            .zip(series)
            .zip(&labels)
            .map(|((e, s), l)| json!({ "id": e.id, "frequency": s.frequency, "labels": l, "forecast": e.forecast, "error": e.error, "quality": e.quality }))
            .collect();
        println!(
            "{}",
            serde_json::to_string_pretty(&json!({ "summary": s, "series": entries }))
                .expect("json")
        );
    } else {
        println!(
            "{} series · horizon {} · ranked by {:?} · validation {:?}\n",
            s.series, opts.horizon, opts.measure, opts.validation
        );
        println!(
            "  {:<24}{:>6}  {:<34}{:>12}{:>9}{:>16}",
            "series", "obs", "best method", "score", "WAPE %", "forecast total"
        );
        for (e, ser) in panel.entries.iter().zip(series) {
            match &e.forecast {
                Some(f) => println!(
                    "  {:<24}{:>6}  {:<34}{:>12.4}{:>9.2}{:>16.4}",
                    e.id,
                    ser.values.len(),
                    f.best.label,
                    f.best.score,
                    f.best.validation.wape,
                    f.forecast.iter().sum::<f64>()
                ),
                None => println!(
                    "  {:<24}{:>6}  error: {}",
                    e.id,
                    ser.values.len(),
                    e.error.as_deref().unwrap_or_default()
                ),
            }
        }
        let wins: Vec<String> = s.wins.iter().map(|(m, n)| format!("{m} {n}")).collect();
        println!("\n  best method counts: {}", wins.join(" · "));
        println!(
            "  pooled WAPE: {:.2}% · pooled sMAPE: {:.2}%",
            s.wape, s.smape
        );
        if s.flagged > 0 {
            println!(
                "  {} series with data-quality findings (see --json)",
                s.flagged
            );
        }
        for cov in &s.coverage {
            let pct =
                |v: Option<f64>| v.map_or("n/a".to_string(), |v| format!("{:.1}%", 100.0 * v));
            println!(
                "  pooled backtest coverage of {:.0}% intervals: model {} · conformal {}",
                100.0 * cov.level,
                pct(cov.model),
                pct(cov.conformal)
            );
        }
        if let Some(c) = &s.arima_search_check {
            println!(
                "  fast ARIMA search: {} of {} sampled series get a different order from the exact search ({:.0}%)",
                c.differing,
                c.sampled,
                100.0 * c.share
            );
        }
        if s.failed > 0 {
            println!("  {} series could not be forecast", s.failed);
        }
    }
    if s.failed > 0 {
        ExitCode::from(1)
    } else {
        ExitCode::SUCCESS
    }
}
