//! `8ball fetch`: download time series to CSV.

use std::path::PathBuf;
use std::process::ExitCode;

use eightball_connectors::{EdgarPeriod, HolidayProvider, Interval, Request, SdmxAgency, fetch};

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
    /// Prometheus-compatible query_range evaluations, not raw metric exports.
    Prometheus {
        /// HTTP(S) server URL (optional path prefix; no credentials/query/fragment).
        #[arg(long)]
        endpoint: String,
        #[arg(long)]
        query: String,
        /// Inclusive Unix seconds; fractional seconds supported.
        #[arg(long, allow_hyphen_values = true)]
        start: f64,
        /// Inclusive Unix seconds.
        #[arg(long, allow_hyphen_values = true)]
        end: f64,
        /// Evaluation interval in seconds (positive).
        #[arg(long)]
        step: f64,
        /// Environment/keychain credential name, not the token itself.
        #[arg(long)]
        bearer_token_env: Option<String>,
    },
    /// FRED series (e.g. GDP, CPIAUCSL, UNRATE); FRED_API_KEY optional.
    Fred {
        series: String,
        /// YYYY-MM-DD: the values as published then (latest ALFRED vintage on or before it).
        #[arg(long)]
        vintage: Option<String>,
    },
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
    /// One SDMX series from the ECB, Eurostat, IMF or BIS (no key). Dates are period starts
    /// (2024-Q2 → 2024-04-01). OECD is not supported (its API blocks non-browser clients).
    #[command(after_help = "Examples:
  8ball fetch sdmx --agency ecb --flow EXR --key D.USD.EUR.SP00.A --start 2024-01
  8ball fetch sdmx --agency eurostat --flow prc_hicp_manr --key M.RCH_A.CP00.EA20
  8ball fetch sdmx --agency imf --flow IMF.STA,CPI --key USA.CPI._T.IX.M
  8ball fetch sdmx --agency bis --flow WS_CBPOL --key M.US")]
    Sdmx {
        /// ecb, eurostat, imf or bis.
        #[arg(long)]
        agency: SdmxAgency,
        /// Dataflow id, e.g. EXR (ECB) or IMF.STA,CPI (IMF).
        #[arg(long)]
        flow: String,
        /// Series key matching exactly one series, e.g. D.USD.EUR.SP00.A.
        #[arg(long)]
        key: String,
        /// First period, e.g. 2020, 2020-01 or 2020-Q1.
        #[arg(long)]
        start: Option<String>,
        /// Last period.
        #[arg(long)]
        end: Option<String>,
    },
    /// US Bureau of Labor Statistics series; BLS_API_KEY optional (raises limits). Without
    /// years, the latest three years; long ranges are fetched in 10-year (20 with a key) chunks.
    #[command(after_help = "Examples:
  8ball fetch bls --series CUUR0000SA0
  8ball fetch bls --series LNS14000000 --start-year 2000 --end-year 2024")]
    Bls {
        /// Series id, e.g. CUUR0000SA0 (CPI-U) or LNS14000000 (unemployment rate).
        #[arg(long)]
        series: String,
        #[arg(long)]
        start_year: Option<u16>,
        /// Default: the current year.
        #[arg(long)]
        end_year: Option<u16>,
    },
    /// US Treasury Fiscal Data: one numeric field by date (no key).
    #[command(after_help = "Examples:
  8ball fetch treasury --dataset v2/accounting/od/avg_interest_rates --field avg_interest_rate_amt --filter security_desc:eq:Treasury%20Bills
  8ball fetch treasury --dataset v2/accounting/od/debt_to_penny --field tot_pub_debt_out_amt --filter record_date:gte:2024-01-01")]
    Treasury {
        /// Endpoint path, e.g. v2/accounting/od/avg_interest_rates.
        #[arg(long)]
        dataset: String,
        /// Numeric field to fetch.
        #[arg(long)]
        field: String,
        #[arg(long, default_value = "record_date")]
        date_field: String,
        /// API filter (field:eq:value, comma-separated); must leave one row per date.
        #[arg(long)]
        filter: Option<String>,
    },
    /// ECB euro reference rates via Frankfurter (no key): QUOTE per BASE on business days.
    #[command(after_help = "Example:
  8ball fetch fx --base EUR --quote USD --from 2024-01-01 --to 2024-03-31")]
    Fx {
        #[arg(long)]
        base: String,
        #[arg(long)]
        quote: String,
        /// First date, YYYY-MM-DD (the series starts at the last business day on or before it).
        #[arg(long)]
        from: String,
        /// Last date, YYYY-MM-DD.
        #[arg(long)]
        to: String,
    },
    /// Public holiday dates (value 1) from Nager.Date or gov.uk (no key); names go into the
    /// description. Use as forecast events with `events_from:` in a model.
    #[command(after_help = "Examples:
  8ball fetch holidays --country US --years 2023-2026
  8ball fetch holidays --country DE --years 2024 --region DE-BY
  8ball fetch holidays --country GB --years 2023-2026 --provider govuk --region scotland")]
    Holidays {
        /// ISO country code, e.g. US (govuk: GB).
        #[arg(long)]
        country: String,
        /// A year or an inclusive range, e.g. 2024 or 2023-2026.
        #[arg(long)]
        years: String,
        /// nager (default) or govuk.
        #[arg(long, default_value = "nager")]
        provider: HolidayProvider,
        /// Nager: a subdivision such as US-CA; govuk: england-and-wales (default), scotland or
        /// northern-ireland.
        #[arg(long)]
        region: Option<String>,
    },
}

/// `2024` or `2023-2026`.
fn parse_years(s: &str) -> Result<(i32, i32), String> {
    let year = |y: &str| {
        y.trim()
            .parse::<i32>()
            .map_err(|_| format!("--years expects YEAR or FROM-TO (got '{s}')"))
    };
    match s.split_once('-') {
        Some((a, b)) => Ok((year(a)?, year(b)?)),
        None => year(s).map(|y| (y, y)),
    }
}

#[derive(Clone, Copy, clap::ValueEnum)]
enum IntervalArg {
    Daily,
    Weekly,
    Monthly,
}

pub fn cmd(a: Args, as_json: bool) -> ExitCode {
    let req = match a.source {
        Source::Prometheus {
            endpoint,
            query,
            start,
            end,
            step,
            bearer_token_env,
        } => Request::Prometheus {
            endpoint,
            query,
            start,
            end,
            step,
            bearer_token_env,
        },
        Source::Fred { series, vintage } => Request::Fred { series, vintage },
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
        Source::Sdmx {
            agency,
            flow,
            key,
            start,
            end,
        } => Request::Sdmx {
            agency,
            flow,
            key,
            start,
            end,
        },
        Source::Bls {
            series,
            start_year,
            end_year,
        } => Request::Bls {
            series,
            start_year,
            end_year,
        },
        Source::Treasury {
            dataset,
            field,
            date_field,
            filter,
        } => Request::Treasury {
            dataset,
            field,
            date_field,
            filter,
        },
        Source::Fx {
            base,
            quote,
            from,
            to,
        } => Request::Fx {
            base,
            quote,
            from,
            to,
        },
        Source::Holidays {
            country,
            years,
            provider,
            region,
        } => match parse_years(&years) {
            Ok((from_year, to_year)) => Request::Holidays {
                country,
                from_year,
                to_year,
                provider,
                region,
            },
            Err(e) => {
                eprintln!("error: {e}");
                return ExitCode::from(2);
            }
        },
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
