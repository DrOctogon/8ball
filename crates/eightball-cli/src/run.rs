//! `8ball run` and `8ball replay`.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::Path;
use std::process::ExitCode;

use eightball_model::{Sampling, content_hash};
use eightball_sim::{RunOptions, SimError, SimResult, run};

/// Folder that relative data paths in a model are resolved against.
pub(crate) fn base_dir(file: &Path) -> Option<std::path::PathBuf> {
    file.parent().map(|p| {
        if p.as_os_str().is_empty() {
            Path::new(".").to_path_buf()
        } else {
            p.to_path_buf()
        }
    })
}
use serde_json::json;

/// 0.95 → "95", 0.975 → "97.5".
fn pct_label(p: f64) -> String {
    format!("{}", (p * 1e4).round() / 100.0)
}

fn tail_name(t: eightball_model::Tail) -> &'static str {
    match t {
        eightball_model::Tail::Lower => "lower",
        eightball_model::Tail::Upper => "upper",
    }
}

fn fmt_num(v: f64) -> String {
    if !v.is_finite() {
        return format!("{v}");
    }
    let a = v.abs();
    if a == 0.0 {
        return "0".into();
    }
    if !(1e-3..1e9).contains(&a) {
        format!("{v:.4e}")
    } else if a >= 100.0 {
        // thousands separators, 2 decimals
        let s = format!("{:.2}", a);
        let (int, frac) = s.split_once('.').unwrap_or((&s, "00"));
        let mut grouped = String::new();
        for (i, ch) in int.chars().enumerate() {
            if i > 0 && (int.len() - i) % 3 == 0 {
                grouped.push(',');
            }
            grouped.push(ch);
        }
        format!("{}{grouped}.{frac}", if v < 0.0 { "-" } else { "" })
    } else {
        format!("{v:.4}")
    }
}

fn report(r: &SimResult) -> String {
    let mut o = String::new();
    let rc = &r.receipt;
    let _ = writeln!(
        o,
        "{} trials · {:?} · seed {} · {} ms · stop: {:?}",
        rc.trials_run, rc.sampling, rc.seed, rc.duration_ms, rc.stop_reason
    );
    for out in &r.outputs {
        let _ = writeln!(
            o,
            "\n{}{}",
            out.name,
            out.label
                .as_ref()
                .map(|l| format!(" — {l}"))
                .unwrap_or_default()
        );
        if let Some(periods) = &out.periods {
            let last = periods.last().map(|p| p.label.clone()).unwrap_or_default();
            let _ = writeln!(
                o,
                "  (per period; statistics below are for the final period, {last})"
            );
        }
        if let Some(t) = &out.text {
            let _ = writeln!(o, "  {:<24}{:>10}{:>9}", "value", "trials", "share");
            for c in &t.categories {
                let _ = writeln!(
                    o,
                    "  {:<24}{:>10}{:>8.1}%",
                    format!("\"{}\"", c.value),
                    c.count,
                    c.share * 100.0
                );
            }
            if out.invalid_trials > 0 {
                let _ = writeln!(o, "  {} error trials excluded", out.invalid_trials);
            }
            continue;
        }
        let Some(s) = &out.summary else {
            let _ = writeln!(o, "  (no valid trials)");
            continue;
        };
        let pct = |p: f64| {
            out.percentiles
                .iter()
                .find(|(q, _)| (*q - p).abs() < 1e-9)
                .map_or(f64::NAN, |x| x.1)
        };
        let rows = [
            ("mean", s.mean),
            ("median", s.median),
            ("std dev", s.std),
            ("P5", pct(0.05)),
            ("P95", pct(0.95)),
            ("min", s.min),
            ("max", s.max),
        ];
        for (k, v) in rows {
            let _ = writeln!(o, "  {k:<10}{:>16}", fmt_num(v));
        }
        if let Some(c) = &out.certainty {
            let lo = c.min.map_or("-inf".into(), fmt_num);
            let hi = c.max.map_or("+inf".into(), fmt_num);
            let _ = writeln!(
                o,
                "  certainty P({lo} ≤ x ≤ {hi}) = {:.2}%",
                c.certainty * 100.0
            );
        }
        if let Some(r) = &out.risk {
            let _ = writeln!(
                o,
                "  VaR {}% ({} tail) = {} · CVaR = {}",
                pct_label(r.confidence),
                tail_name(r.tail),
                fmt_num(r.var),
                fmt_num(r.cvar)
            );
        }
        if let Some(d) = out.risk.as_ref().and_then(|r| r.max_drawdown.as_ref()) {
            let _ = writeln!(
                o,
                "  max drawdown: mean {} · P50 {} · P95 {} · P99 {}",
                fmt_num(d.mean),
                fmt_num(d.p50),
                fmt_num(d.p95),
                fmt_num(d.p99)
            );
        }
        if let Some(c) = &out.capability {
            let f = |v: Option<f64>| v.map_or("—".into(), |x| format!("{x:.3}"));
            let _ = writeln!(
                o,
                "  capability Cp {} · Cpk {} · PPM out of spec {:.0}",
                f(c.cp),
                f(c.cpk),
                c.ppm_total
            );
        }
        if !out.sensitivity.is_empty() {
            let _ = writeln!(o, "  sensitivity (contribution to variance):");
            for se in out.sensitivity.iter().take(5) {
                let bar = "█".repeat((se.contribution_to_variance.abs() * 30.0).round() as usize);
                let _ = writeln!(
                    o,
                    "    {:<20}{:>7.1}%  {bar}",
                    se.assumption,
                    se.contribution_to_variance * 100.0
                );
            }
        }
        if let Some(periods) = &out.periods {
            let _ = writeln!(
                o,
                "  {:<10}{:>14}{:>14}{:>14}",
                "period", "P5", "mean", "P95"
            );
            for p in periods {
                let _ = writeln!(
                    o,
                    "  {:<10}{:>14}{:>14}{:>14}",
                    p.label,
                    fmt_num(p.p5),
                    fmt_num(p.mean),
                    fmt_num(p.p95)
                );
            }
        }
        if out.invalid_trials > 0 {
            let _ = writeln!(o, "  {} invalid (NaN) trials excluded", out.invalid_trials);
        }
    }
    for n in &r.notes {
        let _ = writeln!(o, "\nnote: {n}");
    }
    for w in &r.warnings {
        let _ = writeln!(o, "\nwarning: {w}");
    }
    if !r.attribution.is_empty() {
        let _ = writeln!(o, "\ndata sources:");
        for a in &r.attribution {
            let _ = writeln!(o, "  {a}");
        }
    }
    o
}

pub(crate) fn print_sim_error(e: &SimError, as_json: bool) -> ExitCode {
    match e {
        SimError::Invalid(diags) => {
            if as_json {
                println!("{}", json!({ "ok": false, "diagnostics": diags }));
            } else {
                for d in diags.iter().take(crate::MAX_SHOWN) {
                    eprintln!("{d}");
                }
                if diags.len() > crate::MAX_SHOWN {
                    eprintln!(
                        "… and {} more (use --json for the full list)",
                        diags.len() - crate::MAX_SHOWN
                    );
                }
            }
            ExitCode::from(1)
        }
        SimError::Unsupported(m) => {
            if as_json {
                println!("{}", json!({ "ok": false, "error": m }));
            } else {
                eprintln!("error: {m}");
            }
            ExitCode::from(1)
        }
    }
}

fn write_outputs(dir: &Path, r: &SimResult) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    std::fs::write(
        dir.join("receipt.json"),
        serde_json::to_string_pretty(&r.receipt)? + "\n",
    )?;
    std::fs::write(
        dir.join("results.json"),
        serde_json::to_string_pretty(r)? + "\n",
    )?;
    let mut csv = String::from("trial");
    for a in &r.assumptions {
        csv.push(',');
        csv.push_str(&a.name);
    }
    for o in &r.outputs {
        csv.push(',');
        csv.push_str(&o.name);
    }
    csv.push('\n');
    let n = r.receipt.trials_run as usize;
    for t in 0..n {
        let _ = write!(csv, "{t}");
        for v in r
            .assumptions
            .iter()
            .map(|a| a.values[t])
            .chain(r.outputs.iter().map(|o| o.values[t]))
        {
            // `{}` on f64 is shortest round-trip, so the CSV is lossless.
            let _ = write!(csv, ",{v}");
        }
        csv.push('\n');
    }
    std::fs::write(dir.join("trials.csv"), csv)
}

/// Options for `8ball run`.
pub struct RunArgs {
    pub trials: Option<u64>,
    pub seed: Option<u64>,
    pub sampling: Option<Sampling>,
    pub decisions: Vec<(String, f64)>,
    pub scenario: Option<String>,
    pub out: Option<std::path::PathBuf>,
    /// History message when the run should be recorded.
    pub record: Option<String>,
}

pub fn cmd_run(file: &Path, args: RunArgs, as_json: bool) -> ExitCode {
    let RunArgs {
        trials,
        seed,
        sampling,
        decisions,
        scenario,
        out,
        record,
    } = args;
    let out = out.as_deref();
    let model = match eightball_crypt::load_model(file) {
        Ok(m) => m,
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::from(2);
        }
    };
    // The engine reports missing snapshots too; here the refresh hint can name the file.
    let missing: Vec<_> = eightball_model::snapshot::check(
        &model,
        base_dir(file).as_deref(),
        &file.display().to_string(),
        eightball_model::snapshot::now_unix(),
    )
    .into_iter()
    .filter(|d| d.severity == eightball_model::Severity::Error)
    .collect();
    if !missing.is_empty() {
        return print_sim_error(&SimError::Invalid(missing), as_json);
    }
    let opts = RunOptions {
        base_dir: base_dir(file),
        trials,
        seed,
        sampling,
        decisions: decisions.into_iter().collect(),
        ..Default::default()
    };
    let ran = match &scenario {
        Some(name) => eightball_sim::run_scenario(&model, name, &opts).map(|(_, r)| r),
        None => run(&model, &opts),
    };
    let result = match ran {
        Ok(r) => r,
        Err(e) => return print_sim_error(&e, as_json),
    };
    if let Some(dir) = out
        && let Err(e) = write_outputs(dir, &result)
    {
        eprintln!("cannot write {}: {e}", dir.display());
        return ExitCode::from(2);
    }
    if let Some(message) = record {
        let text = std::fs::read_to_string(file).unwrap_or_default();
        let message = match &scenario {
            Some(name) => format!("{message} (scenario {name})"),
            None => message,
        };
        match eightball_store::History::for_model(file).record_run(&text, &result, &message) {
            Ok(e) => eprintln!("recorded run as history entry {}", e.id),
            Err(e) => eprintln!("warning: could not record history: {e}"),
        }
    }
    if as_json {
        println!("{}", serde_json::to_string_pretty(&result).expect("json"));
    } else {
        print!("{}", report(&result));
        if let Some(dir) = out {
            println!(
                "\nwrote {}/{{receipt.json, results.json, trials.csv}}",
                dir.display()
            );
        }
    }
    ExitCode::SUCCESS
}

pub fn cmd_replay(receipt_path: &Path, model_path: &Path, as_json: bool) -> ExitCode {
    let receipt: serde_json::Value = match std::fs::read_to_string(receipt_path)
        .map_err(|e| e.to_string())
        .and_then(|t| serde_json::from_str(&t).map_err(|e| e.to_string()))
    {
        Ok(v) => v,
        Err(e) => {
            eprintln!("cannot read receipt {}: {e}", receipt_path.display());
            return ExitCode::from(2);
        }
    };
    let model = match eightball_crypt::load_model(model_path) {
        Ok(m) => m,
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::from(2);
        }
    };
    // A scenario run's receipt holds the hash of the scenario's model.
    let scenario = receipt["scenario"].as_str();
    let model = match scenario.map(|s| eightball_model::scenario::apply(&model, s)) {
        None => model,
        Some(Ok(m)) => m,
        Some(Err(d)) => return print_sim_error(&SimError::Invalid(d), as_json),
    };
    let model_matches = receipt["model_sha256"].as_str() == Some(content_hash(&model).as_str());
    let sampling: Option<Sampling> = serde_json::from_value(receipt["sampling"].clone()).ok();
    let decisions: BTreeMap<String, f64> =
        serde_json::from_value(receipt["decisions"].clone()).unwrap_or_default();
    let opts = RunOptions {
        base_dir: base_dir(model_path),
        trials: receipt["trials_run"].as_u64(),
        seed: receipt["seed"].as_u64(),
        sampling,
        decisions,
        ..Default::default()
    };
    let result = match run(&model, &opts) {
        Ok(r) => r,
        Err(e) => return print_sim_error(&e, as_json),
    };
    let expected: BTreeMap<String, String> =
        serde_json::from_value(receipt["outputs_sha256"].clone()).unwrap_or_default();
    let identical = expected == result.receipt.outputs_sha256;
    let same_platform = receipt["platform"].as_str() == Some(result.receipt.platform.as_str());
    if as_json {
        println!(
            "{}",
            json!({ "identical": identical, "model_matches": model_matches, "same_platform": same_platform,
                    "expected": expected, "actual": result.receipt.outputs_sha256 })
        );
    } else {
        if !model_matches {
            eprintln!("warning: the model has changed since this receipt was produced");
        }
        if identical {
            println!(
                "replay identical: {} trials, seed {}",
                result.receipt.trials_run, result.receipt.seed
            );
        } else {
            println!("replay DIFFERS from the receipt");
            if !same_platform {
                println!(
                    "(different platform: bit-identity is only guaranteed on the same platform)"
                );
            }
        }
    }
    if identical {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    }
}

pub fn cmd_sensitivity(file: &Path, samples: u64, seed: Option<u64>, as_json: bool) -> ExitCode {
    let model = match eightball_crypt::load_model(file) {
        Ok(m) => m,
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::from(2);
        }
    };
    let r = match eightball_sim::sobol::sobol(
        &model,
        &RunOptions {
            base_dir: base_dir(file),
            seed,
            ..Default::default()
        },
        samples,
    ) {
        Ok(r) => r,
        Err(e) => return print_sim_error(&e, as_json),
    };
    if as_json {
        println!("{}", serde_json::to_string_pretty(&r).expect("json"));
        return ExitCode::SUCCESS;
    }
    println!(
        "Sobol indices · N = {} · {} evaluations · seed {}",
        r.samples, r.evaluations, r.seed
    );
    for o in &r.outputs {
        println!("\n{}  (variance {})", o.output, fmt_num(o.variance));
        println!("  {:<22}{:>12}{:>12}", "assumption", "first-order", "total");
        for i in &o.indices {
            println!(
                "  {:<22}{:>12.3}{:>12.3}",
                i.assumption, i.first_order, i.total
            );
        }
        let interaction = 1.0 - o.indices.iter().map(|i| i.first_order).sum::<f64>();
        if interaction > 0.05 {
            println!(
                "  ≈{:.0}% of variance comes from interactions between assumptions",
                interaction * 100.0
            );
        }
    }
    for w in &r.warnings {
        println!("\nwarning: {w}");
    }
    ExitCode::SUCCESS
}

fn load_or_exit(file: &Path) -> Result<eightball_model::Model, ExitCode> {
    eightball_crypt::load_model(file).map_err(|e| {
        eprintln!("{e}");
        ExitCode::from(2)
    })
}

pub fn cmd_tornado(file: &Path, percentiles: &[f64], as_json: bool) -> ExitCode {
    let model = match load_or_exit(file) {
        Ok(m) => m,
        Err(c) => return c,
    };
    let r = match eightball_sim::tornado::tornado(
        &model,
        &RunOptions {
            base_dir: base_dir(file),
            ..Default::default()
        },
        percentiles,
    ) {
        Ok(r) => r,
        Err(e) => return print_sim_error(&e, as_json),
    };
    if as_json {
        println!("{}", serde_json::to_string_pretty(&r).expect("json"));
        return ExitCode::SUCCESS;
    }
    let pcts: Vec<String> = r
        .percentiles
        .iter()
        .map(|p| format!("P{}", (p * 100.0).round()))
        .collect();
    for o in &r.outputs {
        println!(
            "\n{}  (base case, all assumptions at median: {})",
            o.output,
            fmt_num(o.base)
        );
        print!("  {:<22}", "assumption");
        for p in &pcts {
            print!("{p:>14}");
        }
        println!("{:>14}", "swing");
        for b in &o.bars {
            print!("  {:<22}", b.assumption);
            for p in &b.points {
                print!("{:>14}", fmt_num(p.output));
            }
            println!("{:>14}", fmt_num(b.swing));
        }
    }
    for w in &r.warnings {
        println!("\nwarning: {w}");
    }
    ExitCode::SUCCESS
}

/// Report files to write (at least one).
pub struct ReportFiles {
    pub html: Option<std::path::PathBuf>,
    pub pdf: Option<std::path::PathBuf>,
    pub xlsx: Option<std::path::PathBuf>,
}

pub fn cmd_report(
    file: &Path,
    files: ReportFiles,
    trials: Option<u64>,
    seed: Option<u64>,
    scenario: Option<&str>,
) -> ExitCode {
    let model = match load_or_exit(file) {
        Ok(m) => m,
        Err(c) => return c,
    };
    let opts = RunOptions {
        base_dir: base_dir(file),
        trials,
        seed,
        ..Default::default()
    };
    let ran = match scenario {
        Some(name) => eightball_sim::run_scenario(&model, name, &opts),
        None => run(&model, &opts).map(|r| (model, r)),
    };
    let (model, result) = match ran {
        Ok(r) => r,
        Err(e) => return print_sim_error(&e, false),
    };
    let today = eightball_report::today_utc();
    let mut outputs: Vec<(&Path, Vec<u8>)> = Vec::new();
    if let Some(p) = &files.html {
        outputs.push((
            p,
            eightball_report::render(&model, &result, &today).into_bytes(),
        ));
    }
    if let Some(p) = &files.pdf {
        outputs.push((p, eightball_report::render_pdf(&model, &result, &today)));
    }
    if let Some(p) = &files.xlsx {
        match eightball_report::render_xlsx(&model, &result, &today) {
            Ok(bytes) => outputs.push((p, bytes)),
            Err(e) => {
                eprintln!("error: {e}");
                return ExitCode::from(2);
            }
        }
    }
    for (path, bytes) in outputs {
        if let Err(e) = std::fs::write(path, bytes) {
            eprintln!("cannot write {}: {e}", path.display());
            return ExitCode::from(2);
        }
        println!("wrote {}", path.display());
    }
    ExitCode::SUCCESS
}
