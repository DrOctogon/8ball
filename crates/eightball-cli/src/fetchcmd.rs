//! `8ball fetch`: download a public time series (FRED, World Bank, SEC EDGAR, market data) to CSV.

use std::path::PathBuf;
use std::process::ExitCode;

use eightball_connectors::{EdgarPeriod, Interval, Request, fetch};

#[derive(clap::Args)]
pub struct Args {
    #[command(subcommand)]
    source: Source,
    /// CSV file to write (default: print to stdout).
    #[arg(long, short, global = true)]
    out: Option<PathBuf>,
}

#[derive(clap::Subcommand)]
enum Source {
    /// FRED series (e.g. GDP, CPIAUCSL, UNRATE); FRED_API_KEY optional.
    Fred { series: String },
    /// World Bank indicator for a country (e.g. US NY.GDP.MKTP.CD).
    WorldBank { country: String, indicator: String },
    /// SEC EDGAR XBRL concept for a company (ticker or CIK), e.g. AAPL Revenues.
    Edgar {
        company: String,
        concept: String,
        #[arg(long, default_value = "us-gaap")]
        taxonomy: String,
        /// Quarterly values instead of annual.
        #[arg(long)]
        quarterly: bool,
    },
    /// Alpha Vantage prices (ALPHAVANTAGE_API_KEY).
    AlphaVantage {
        symbol: String,
        #[arg(long, value_enum, default_value = "daily")]
        interval: IntervalArg,
    },
    /// Polygon daily closes (POLYGON_API_KEY).
    Polygon {
        symbol: String,
        #[arg(long)]
        from: String,
        #[arg(long)]
        to: String,
    },
    /// Tiingo daily adjusted closes (TIINGO_API_KEY).
    Tiingo {
        symbol: String,
        #[arg(long)]
        from: String,
        #[arg(long)]
        to: String,
    },
}

#[derive(Clone, Copy, clap::ValueEnum)]
enum IntervalArg {
    Daily,
    Weekly,
    Monthly,
}

pub fn cmd(a: Args, as_json: bool) -> ExitCode {
    let req = match a.source {
        Source::Fred { series } => Request::Fred { series },
        Source::WorldBank { country, indicator } => Request::WorldBank { country, indicator },
        Source::Edgar {
            company,
            concept,
            taxonomy,
            quarterly,
        } => Request::Edgar {
            company,
            concept,
            taxonomy,
            period: if quarterly {
                EdgarPeriod::Quarterly
            } else {
                EdgarPeriod::Annual
            },
        },
        Source::AlphaVantage { symbol, interval } => Request::AlphaVantage {
            symbol,
            interval: match interval {
                IntervalArg::Daily => Interval::Daily,
                IntervalArg::Weekly => Interval::Weekly,
                IntervalArg::Monthly => Interval::Monthly,
            },
        },
        Source::Polygon { symbol, from, to } => Request::Polygon { symbol, from, to },
        Source::Tiingo { symbol, from, to } => Request::Tiingo { symbol, from, to },
    };
    let f = match fetch(&req) {
        Ok(f) => f,
        Err(e) => {
            eprintln!("error: {e}");
            return ExitCode::from(1);
        }
    };
    match &a.out {
        None if !as_json => print!("{}", f.to_csv()),
        None => println!("{}", serde_json::to_string_pretty(&f).expect("json")),
        Some(p) => {
            if let Some(parent) = p.parent().filter(|d| !d.as_os_str().is_empty()) {
                let _ = std::fs::create_dir_all(parent);
            }
            if let Err(e) = std::fs::write(p, f.to_csv()) {
                eprintln!("cannot write {}: {e}", p.display());
                return ExitCode::from(2);
            }
            eprintln!(
                "{}: {} values, {} … {} → {}",
                f.description,
                f.values.len(),
                f.labels.first().map_or("", String::as_str),
                f.labels.last().map_or("", String::as_str),
                p.display()
            );
        }
    }
    ExitCode::SUCCESS
}
