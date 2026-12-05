//! Hierarchical reconciliation of a JSON request; no model fitting or network access.

use std::path::PathBuf;
use std::process::ExitCode;

use eightball_forecast::reconcile::{Method, ReconcileRequest, reconcile};

#[derive(clap::Args)]
pub struct Args {
    /// JSON with hierarchy [{parent,child}], series [{id,labels,forecast,paths?,residuals?}],
    /// interval?, method?, level?, non_negative?.
    file: PathBuf,
    /// Override the request's method: bottom_up, top_down, middle_out, ols, wls_struct,
    /// wls_var or mint_shrink.
    #[arg(long)]
    method: Option<String>,
    /// Middle-out anchor depth (0 = roots).
    #[arg(long)]
    level: Option<usize>,
    /// Constrain reconciled forecasts and paths to be ≥ 0.
    #[arg(long)]
    non_negative: bool,
}

pub fn cmd(args: Args, as_json: bool) -> ExitCode {
    let run = || -> Result<_, String> {
        let text = std::fs::read_to_string(&args.file)
            .map_err(|e| format!("cannot read {}: {e}", args.file.display()))?;
        let mut request: ReconcileRequest =
            serde_json::from_str(&text).map_err(|e| format!("reconciliation JSON: {e}"))?;
        if let Some(m) = &args.method {
            request.method = serde_json::from_value::<Method>(serde_json::json!(m))
                .map_err(|_| format!("unknown reconciliation method '{m}'"))?;
        }
        if args.level.is_some() {
            request.level = args.level;
        }
        request.non_negative |= args.non_negative;
        reconcile(&request)
    };
    let result = match run() {
        Ok(result) => result,
        Err(e) => {
            eprintln!("error: {e}");
            return ExitCode::from(2);
        }
    };
    if as_json {
        println!(
            "{}",
            serde_json::to_string_pretty(&result).expect("finite reconciliation")
        );
    } else {
        println!(
            "{} · {} nodes · {} periods",
            result.method,
            result.series.len(),
            result.labels.len()
        );
        for node in &result.series {
            println!("  {:?}: {:?}", node.id, node.forecast);
        }
        for note in &result.notes {
            println!("  note: {note}");
        }
    }
    ExitCode::SUCCESS
}
