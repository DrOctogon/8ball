//! `8ball fit`: rank distributions for a data column.

use std::path::Path;
use std::process::ExitCode;

use eightball_stats::fit::{RankBy, fit};
use serde_json::json;

/// Minimal delimited-text reader (header row, optional double quotes).
/// Full format support (XLSX, Parquet, …) arrives with the data layer in M3.
fn read_column(path: &Path, column: Option<&str>) -> Result<(String, Vec<f64>), String> {
    let text = eightball_crypt::read_to_string(path)
        .map_err(|e| format!("cannot read {}: {e}", path.display()))?;
    let delim = if path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("tsv"))
    {
        '\t'
    } else {
        ','
    };
    let split = |line: &str| -> Vec<String> {
        line.split(delim)
            .map(|c| c.trim().trim_matches('"').to_string())
            .collect()
    };
    let mut lines = text.lines().filter(|l| !l.trim().is_empty());
    let header = split(lines.next().ok_or("file is empty")?);
    let rows: Vec<Vec<String>> = lines.map(split).collect();
    let numeric = |i: usize| {
        rows.iter()
            .filter_map(|r| r.get(i)?.parse::<f64>().ok())
            .collect::<Vec<f64>>()
    };
    let idx = match column {
        Some(c) => header
            .iter()
            .position(|h| h == c)
            .ok_or_else(|| format!("no column '{c}' (have: {})", header.join(", ")))?,
        None => {
            // Prefer measurement-like columns: non-integer values, and not named like an id.
            let candidates: Vec<usize> = (0..header.len())
                .filter(|&i| numeric(i).len() >= 5)
                .collect();
            let id_like = |i: usize| {
                let h = header[i].to_ascii_lowercase();
                h == "id" || h.ends_with("_id") || h.ends_with(" id") || h == "index" || h == "row"
            };
            let fractional = |i: usize| numeric(i).iter().any(|v| v.fract() != 0.0);
            let pick = candidates
                .iter()
                .copied()
                .find(|&i| fractional(i) && !id_like(i))
                .or_else(|| candidates.iter().copied().find(|&i| !id_like(i)))
                .or_else(|| candidates.first().copied())
                .ok_or("no numeric column with at least 5 values")?;
            if candidates.len() > 1 {
                eprintln!(
                    "note: fitting column '{}' (use --column to choose)",
                    header[pick]
                );
            }
            pick
        }
    };
    let values = numeric(idx);
    let skipped = rows.len() - values.len();
    if skipped > 0 {
        eprintln!(
            "note: skipped {skipped} non-numeric or missing value(s) in '{}'",
            header[idx]
        );
    }
    Ok((header[idx].clone(), values))
}

pub fn cmd_fit(
    file: &Path,
    column: Option<&str>,
    families: &[String],
    rank: RankBy,
    top: usize,
    as_json: bool,
) -> ExitCode {
    let (name, data) = match read_column(file, column) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("error: {e}");
            return ExitCode::from(2);
        }
    };
    let fams: Vec<&str> = families.iter().map(String::as_str).collect();
    let results = match fit(&data, (!fams.is_empty()).then_some(fams.as_slice()), rank) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("error: {e}");
            return ExitCode::from(1);
        }
    };
    if as_json {
        println!(
            "{}",
            serde_json::to_string_pretty(
                &json!({ "column": name, "n": data.len(), "rank_by": rank, "fits": results })
            )
            .expect("json")
        );
        return ExitCode::SUCCESS;
    }
    println!("{} values from '{name}', ranked by {rank:?}\n", data.len());
    println!(
        "  {:<18}{:>10}{:>10}{:>10}{:>12}",
        "distribution", "A-D", "K-S", "K-S p", "AIC"
    );
    // Unranked fits (kernel density) are always listed, after the ranked ones.
    let ranked = results.iter().filter(|r| r.ranked).take(top);
    for r in ranked.chain(results.iter().filter(|r| !r.ranked)) {
        let aic = if r.ranked {
            format!("{:.2}", r.aic)
        } else {
            "not ranked".into()
        };
        println!(
            "  {:<18}{:>10.4}{:>10.4}{:>10.3}{:>12}",
            r.dist.kind(),
            r.anderson_darling,
            r.ks,
            r.ks_p_value,
            aic
        );
    }
    if let Some(best) = results.iter().find(|r| r.ranked) {
        let v =
            eightball_model::io::presentable_value(serde_json::to_value(&best.dist).expect("json"));
        let yaml = serde_json::to_string(&v)
            .expect("json")
            .replace(',', ", ")
            .replace(':', ": ");
        println!("\nbest fit (paste into assumptions):\n  {name}:\n    dist: {yaml}");
    }
    ExitCode::SUCCESS
}
