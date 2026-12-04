//! `8ball data refresh`: rewrite fetch-backed data snapshots; `8ball data resample`: downsample a
//! dated series to calendar periods; `8ball data sources`: list the admitted sources.

use std::path::PathBuf;
use std::process::ExitCode;

#[derive(clap::Subcommand)]
pub enum Action {
    /// Fetch the `fetch:` request of data entries and rewrite their snapshot files (and
    /// `<source>.meta.json`). Runs and validation never fetch; this is the only command that does.
    Refresh {
        file: PathBuf,
        /// Data entries to refresh (default: every entry with `fetch:`).
        names: Vec<String>,
    },
    /// Downsample a dated series to calendar periods, as a data entry's `resample:` does: weeks
    /// are labelled by their last day, months, quarters and years by their first day, and
    /// periods without values are empty. Writes `<time>,<value>` CSV.
    Resample {
        file: PathBuf,
        /// Time column (default: the first column of dates).
        #[arg(long)]
        time: Option<String>,
        /// Value column (default: the first numeric column).
        #[arg(long)]
        value: Option<String>,
        /// Sheet or table for multi-table files.
        #[arg(long)]
        sheet: Option<String>,
        #[arg(long, value_parser = ["daily", "weekly", "monthly", "quarterly", "yearly"])]
        to: String,
        #[arg(long, value_parser = ["sum", "mean", "last", "first", "max", "min"])]
        how: String,
        /// Last day of a week (with `--to weekly`; default sun).
        #[arg(long, value_parser = ["mon", "tue", "wed", "thu", "fri", "sat", "sun"])]
        week_end: Option<String>,
        /// CSV file to write (default: print to stdout).
        #[arg(long, short)]
        out: Option<PathBuf>,
    },
    /// List the admitted public data sources (docs/data-sources.md): key need, licence and
    /// publisher; `--json` adds terms, attribution, cadence and an example `fetch:` request.
    Sources,
}

pub fn cmd(action: Action, as_json: bool) -> ExitCode {
    let (file, names) = match action {
        Action::Refresh { file, names } => (file, names),
        Action::Sources => {
            sources(as_json);
            return ExitCode::SUCCESS;
        }
        Action::Resample {
            file,
            time,
            value,
            sheet,
            to,
            how,
            week_end,
            out,
        } => {
            let r = serde_json::json!({ "to": to, "how": how, "week_end": week_end });
            return match resample(&file, time, value, sheet, r, out.as_deref(), as_json) {
                Ok(()) => ExitCode::SUCCESS,
                Err(e) => {
                    eprintln!("error: {e}");
                    ExitCode::from(1)
                }
            };
        }
    };
    let model = match eightball_crypt::load_model(&file) {
        Ok(m) => m,
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::from(2);
        }
    };
    let base = crate::run::base_dir(&file).unwrap_or_else(|| PathBuf::from("."));
    let refreshed = match eightball_connectors::refresh(&model, &base, &names) {
        Ok(r) => r,
        Err(e) => {
            if as_json {
                println!("{}", serde_json::json!({ "ok": false, "error": e }));
            } else {
                eprintln!("error: {e}");
            }
            return ExitCode::from(1);
        }
    };
    if as_json {
        println!(
            "{}",
            serde_json::to_string_pretty(
                &serde_json::json!({ "ok": true, "refreshed": refreshed })
            )
            .expect("json")
        );
    } else if refreshed.is_empty() {
        println!("no data entries with `fetch:` in {}", file.display());
    } else {
        for r in &refreshed {
            println!(
                "{}: {} values, {} … {} → {}\n  {}",
                r.name,
                r.values,
                r.first.as_deref().unwrap_or(""),
                r.last.as_deref().unwrap_or(""),
                r.source,
                r.meta.attribution
            );
        }
    }
    ExitCode::SUCCESS
}

fn resample(
    file: &std::path::Path,
    time: Option<String>,
    value: Option<String>,
    sheet: Option<String>,
    r: serde_json::Value,
    out: Option<&std::path::Path>,
    as_json: bool,
) -> Result<(), String> {
    let r: eightball_model::Resample = serde_json::from_value(r).map_err(|e| e.to_string())?;
    if r.week_end.is_some() && r.to != eightball_model::ResampleFrequency::Weekly {
        return Err("--week-end only applies to --to weekly".into());
    }
    let table = eightball_data::load(file, sheet.as_deref()).map_err(|e| e.to_string())?;
    let s = eightball_data::series(&table, time.as_deref(), value.as_deref())
        .map_err(|e| e.to_string())?;
    let s = eightball_sim::forecasting::resample(&s, &r)?;
    let mut csv = format!("{},{}\n", s.time.as_deref().unwrap_or("date"), s.name);
    for (l, v) in s.labels.iter().zip(&s.values) {
        csv.push_str(&format!(
            "{l},{}\n",
            v.map_or(String::new(), |v| v.to_string())
        ));
    }
    match out {
        None if as_json => println!("{}", serde_json::to_string_pretty(&s).expect("json")),
        None => print!("{csv}"),
        Some(p) => {
            std::fs::write(p, csv).map_err(|e| format!("cannot write {}: {e}", p.display()))?;
            eprintln!(
                "{} periods, {} … {} → {}",
                s.labels.len(),
                s.labels.first().map_or("", String::as_str),
                s.labels.last().map_or("", String::as_str),
                p.display()
            );
        }
    }
    Ok(())
}

fn sources(as_json: bool) {
    if as_json {
        let v = eightball_mcp::call("list_data_sources", &serde_json::json!({}))
            .expect("the catalog lists");
        println!("{}", serde_json::to_string_pretty(&v).expect("json"));
        return;
    }
    for s in eightball_connectors::catalog() {
        let key = match (s.key_env, s.key_required) {
            (None, _) => "no key".to_string(),
            (Some(k), false) => format!("optional {k}"),
            (Some(k), true) => format!("needs {k}"),
        };
        println!(
            "{:<15} {}\n                {key} · {}",
            s.name, s.publisher, s.licence
        );
    }
}
