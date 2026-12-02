//! Bundled example models (Crystal Ball tutorials and more) and the data files they read.

use std::path::{Path, PathBuf};

pub struct Template {
    pub id: &'static str,
    pub name: &'static str,
    pub text: &'static str,
}

macro_rules! t {
    ($id:literal, $name:literal) => {
        Template {
            id: $id,
            name: $name,
            text: include_str!(concat!("../../../templates/", $id, ".8ball.yaml")),
        }
    };
}

pub const TEMPLATES: &[Template] = &[
    t!("futura-apartments", "Futura Apartments (CB tutorial 1)"),
    t!("vision-research", "Vision Research (CB tutorial 2)"),
    t!(
        "loan-process-quality",
        "Loan Process Quality (CB tutorial 3)"
    ),
    t!("saas-dcf", "SaaS DCF (multi-period)"),
    t!("airline-capacity", "Airline capacity (forecast-backed)"),
    t!("toledo-gas", "Toledo Gas (regression forecast)"),
    t!(
        "tropical-shampoo",
        "Tropical shampoo (forecast with events)"
    ),
    t!("inventory-order", "Seasonal inventory order (optimization)"),
    t!(
        "loan-process-improvement",
        "Loan process improvement (multi-objective)"
    ),
    t!("reorder-point", "Reorder point and safety stock (EOQ)"),
    t!("sq-policy", "(s, Q) inventory policy (multi-period)"),
    t!("spare-parts", "Spare parts (intermittent-demand forecast)"),
    t!("segment-pricing", "Segment pricing"),
    t!("seat-protection", "Two-fare seat protection (Littlewood)"),
    t!("competitive-pricing", "Competitive pricing (multi-period)"),
    t!(
        "shop-hierarchy-plan",
        "Shop staffing (hierarchical forecast)"
    ),
    t!(
        "european-option",
        "European call option (GBM vs Black–Scholes)"
    ),
    t!("portfolio-var", "Portfolio VaR and expected shortfall"),
    t!("cvar-allocation", "Mean-CVaR allocation (optimization)"),
];

/// Data files the templates reference, by path relative to the template.
pub const DATA: &[(&str, &str)] = &[
    (
        "data/airline-passengers.csv",
        include_str!("../../../templates/data/airline-passengers.csv"),
    ),
    (
        "data/toledo-gas.csv",
        include_str!("../../../templates/data/toledo-gas.csv"),
    ),
    (
        "data/tropical-shampoo.csv",
        include_str!("../../../templates/data/tropical-shampoo.csv"),
    ),
    (
        "data/spare-parts.csv",
        include_str!("../../../templates/data/spare-parts.csv"),
    ),
    (
        "data/shop-sales.csv",
        include_str!("../../../templates/data/shop-sales.csv"),
    ),
    (
        "data/region-product-sales.csv",
        include_str!("../../../templates/data/region-product-sales.csv"),
    ),
    (
        "shop-hierarchy.csv",
        include_str!("../../../templates/shop-hierarchy.csv"),
    ),
];

pub fn get(id: &str) -> Option<&'static Template> {
    TEMPLATES.iter().find(|t| t.id == id)
}

/// Write the template data files under `dir` (creating `dir/data/`).
pub fn write_data(dir: &Path) -> std::io::Result<()> {
    for (rel, body) in DATA {
        let p = dir.join(rel);
        if let Some(parent) = p.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(&p, body)?;
    }
    Ok(())
}

/// A temp folder holding the template data, so an unsaved template can resolve `data/…`.
pub fn data_dir() -> Option<PathBuf> {
    static DIR: std::sync::OnceLock<Option<PathBuf>> = std::sync::OnceLock::new();
    DIR.get_or_init(|| {
        let dir =
            std::env::temp_dir().join(format!("8ball-templates-{}", env!("CARGO_PKG_VERSION")));
        write_data(&dir).ok().map(|()| dir)
    })
    .clone()
}

#[cfg(test)]
mod tests {
    #[test]
    fn every_template_parses_and_its_data_exists() {
        for t in super::TEMPLATES {
            assert!(t.text.contains("schema: 8ball/v0"), "{}", t.id);
            for line in t.text.lines().filter(|l| l.contains("source: data/")) {
                let rel = line
                    .split("source:")
                    .nth(1)
                    .unwrap()
                    .split([',', '}'])
                    .next()
                    .unwrap()
                    .trim();
                assert!(
                    super::DATA.iter().any(|(p, _)| *p == rel),
                    "{}: {rel}",
                    t.id
                );
            }
        }
    }
}
