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
    t!(
        "saas-dcf-scenarios",
        "SaaS DCF scenarios (bear, bull, discount rate)"
    ),
    t!("airline-capacity", "Airline capacity (forecast-backed)"),
    t!("toledo-gas", "Toledo Gas (regression forecast)"),
    t!(
        "tropical-shampoo",
        "Tropical shampoo (forecast with events)"
    ),
    t!(
        "promo-price-demand",
        "Promo price demand (regression with ARIMA errors)"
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
    t!(
        "fx-exposed-cash-flow",
        "FX-exposed cash flow (fetched ECB rates)"
    ),
    t!(
        "weather-driven-demand",
        "Weather-driven demand (fetched NASA POWER temperature)"
    ),
    t!(
        "holiday-aware-sales",
        "Holiday-aware sales (fetched GOV.UK bank holidays)"
    ),
    t!(
        "cpi-indexed-contract",
        "CPI-indexed contract (fetched BLS CPI)"
    ),
    t!(
        "beauty-product-launch",
        "Beauty: serum launch (trial and repeat)"
    ),
    t!(
        "beauty-product-launch-estimated",
        "Beauty: serum launch (promotion lift estimated from sales)"
    ),
    t!(
        "beauty-shade-range-inventory",
        "Beauty: foundation shade-range production (optimization)"
    ),
    t!(
        "beauty-holiday-gift-sets",
        "Beauty: holiday gift-set build (newsvendor)"
    ),
    t!(
        "beauty-trade-promotion-roi",
        "Beauty: trade promotion ROI (depth and duration)"
    ),
    t!(
        "beauty-trade-promotion-roi-estimated",
        "Beauty: trade promotion ROI (elasticity estimated from sales)"
    ),
    t!(
        "beauty-influencer-marketing-mix",
        "Beauty: influencer and media budget mix (mean-CVaR)"
    ),
    t!(
        "beauty-ingredient-cost-risk",
        "Beauty: ingredient and FX margin at risk (fetched BLS PPI, ECB rates)"
    ),
    t!(
        "nail-gel-polish-launch",
        "Nail: gel polish launch (test market or national, decision tree)"
    ),
    t!(
        "nail-salon-unit-economics",
        "Nail: salon unit economics (commission or booth rent, gel price)"
    ),
    t!(
        "nail-press-on-dtc-subscription",
        "Nail: press-on DTC subscription (CAC, churn, cohort value)"
    ),
    t!(
        "nail-shade-seasonality-inventory",
        "Nail: core and trend shade order (forecast from synthetic sales)"
    ),
    t!(
        "nail-salon-expansion-scenarios",
        "Nail: second salon location (scenarios)"
    ),
    t!(
        "nail-reformulation-compliance",
        "Nail: gel reformulation for an ingredient restriction (EU TPO case)"
    ),
    t!(
        "winery-frost-yield-risk",
        "Wine: frost protection for a vineyard block (NASA POWER frost nights)"
    ),
    t!(
        "winery-barrel-aging-cash",
        "Wine: cash tied up in barrel aging and the release age"
    ),
    t!(
        "winery-club-vs-three-tier",
        "Wine: wine club vs three-tier distribution channel mix"
    ),
    t!(
        "winery-vineyard-buy-vs-contract",
        "Wine: buy a vineyard or contract grapes (scenarios)"
    ),
    t!(
        "winery-packaging-cost-lock",
        "Wine: lock the glass bottle price or buy at market (BLS PPI)"
    ),
    // Wine club retention and growth (e43).
    t!(
        "winery-club-growth-ltv",
        "Wine: club growth, member lifetime value and payback (monthly)"
    ),
    t!(
        "winery-club-design",
        "Wine: club design, discount, shipments and skips (Pareto front)"
    ),
    t!(
        "winery-club-retention-spend",
        "Wine: club retention spend on onboarding, events and outreach (VOI)"
    ),
    t!(
        "winery-club-tiers",
        "Wine: club tiers and offering downgrades instead of cancellations"
    ),
    t!(
        "winery-club-acquisition-mix",
        "Wine: club sign-up budget across tasting room, events, ads and referrals"
    ),
    t!(
        "winery-club-loyalty-points",
        "Wine: club loyalty points, four designs against no programme (scenarios, VOI)"
    ),
    // End of wine club.
    t!(
        "beverage-retail-launch",
        "Beverage: functional drink retail launch (region first or national, decision tree)"
    ),
    t!(
        "beverage-copacker-vs-own-line",
        "Beverage: co-packer or own canning line (5-year NPV)"
    ),
    t!(
        "beverage-kombucha-shelf-life",
        "Beverage: kombucha shelf life and 0.5% ABV compliance (TTB threshold)"
    ),
    t!(
        "beverage-ingredient-cost-risk",
        "Beverage: can, sugar and functional-ingredient cost risk (fetched BLS PPI)"
    ),
    t!(
        "beverage-dtc-subscription",
        "Beverage: DTC case subscription (CAC, churn, shipping, cohort value)"
    ),
    // Real estate, residential (e41). Commercial (re-com-*) entries go after this block.
    t!(
        "re-res-single-family-rental",
        "Real estate: single-family rental (IRR, scenarios, FRED data)"
    ),
    t!(
        "re-res-small-multifamily-value-add",
        "Real estate: small multifamily value-add (sell or refinance and hold)"
    ),
    t!(
        "re-res-fix-and-flip",
        "Real estate: fix and flip (maximum offer, decision table)"
    ),
    t!(
        "re-res-build-to-rent",
        "Real estate: build to rent (development spread, BLS PPI history)"
    ),
    t!(
        "re-res-rent-vs-buy",
        "Real estate: rent vs buy for a household (break-even year)"
    ),
    // End of real estate, residential.
    // Real estate, commercial (e41).
    t!(
        "re-com-office-lease-renew-vs-relocate",
        "Real estate: office lease renew or relocate (tenant's occupancy cost)"
    ),
    t!(
        "re-com-multi-tenant-acquisition",
        "Real estate: multi-tenant acquisition (levered IRR, DSCR, scenarios)"
    ),
    t!(
        "re-com-industrial-development",
        "Real estate: warehouse development, sell or hold (fetched PPI)"
    ),
    t!(
        "re-com-refinance-rate-risk",
        "Real estate: refinance a maturing loan under rate risk (FRED GS10)"
    ),
    t!(
        "re-com-deal-portfolio",
        "Real estate: choose deals under an equity budget and a CVaR limit"
    ),
    t!(
        "product-launch-decision-tree",
        "Product launch decision tree (test market, launch or license)"
    ),
    t!(
        "product-launch-decision-tree-simulated",
        "Product launch decision tree (simulated profits, risk-averse)"
    ),
    t!(
        "da-market-test-value",
        "Decision analysis: is a market test worth it? (decision tree, EVPI)"
    ),
    t!(
        "da-grape-contract-risk-attitude",
        "Decision analysis: grape contract or spot market (risk attitude)"
    ),
    t!(
        "da-kombucha-pilot-options",
        "Decision analysis: kombucha pilot with expand-or-stop options (staged)"
    ),
    t!(
        "da-winery-capital-portfolio",
        "Decision analysis: winery capital projects under a budget (portfolio)"
    ),
    t!(
        "da-sensitivity-and-scenarios",
        "Decision analysis: rosé launch sensitivity and scenarios"
    ),
];

/// Data files the templates reference, by path relative to the template, with the snapshot
/// metadata (`<source>.meta.json`) of fetch-backed entries.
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
        "data/promo-price-demand.csv",
        include_str!("../../../templates/data/promo-price-demand.csv"),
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
        "data/eur-usd.csv",
        include_str!("../../../templates/data/eur-usd.csv"),
    ),
    (
        "data/eur-usd.csv.meta.json",
        include_str!("../../../templates/data/eur-usd.csv.meta.json"),
    ),
    (
        "data/chicago-temperature.csv",
        include_str!("../../../templates/data/chicago-temperature.csv"),
    ),
    (
        "data/chicago-temperature.csv.meta.json",
        include_str!("../../../templates/data/chicago-temperature.csv.meta.json"),
    ),
    (
        "data/daily-drinks-demand.csv",
        include_str!("../../../templates/data/daily-drinks-demand.csv"),
    ),
    (
        "data/daily-shop-sales.csv",
        include_str!("../../../templates/data/daily-shop-sales.csv"),
    ),
    (
        "data/uk-bank-holidays.csv",
        include_str!("../../../templates/data/uk-bank-holidays.csv"),
    ),
    (
        "data/uk-bank-holidays.csv.meta.json",
        include_str!("../../../templates/data/uk-bank-holidays.csv.meta.json"),
    ),
    (
        "data/cpi-u.csv",
        include_str!("../../../templates/data/cpi-u.csv"),
    ),
    (
        "data/cpi-u.csv.meta.json",
        include_str!("../../../templates/data/cpi-u.csv.meta.json"),
    ),
    (
        "data/ppi-fragrance-materials.csv",
        include_str!("../../../templates/data/ppi-fragrance-materials.csv"),
    ),
    (
        "data/ppi-fragrance-materials.csv.meta.json",
        include_str!("../../../templates/data/ppi-fragrance-materials.csv.meta.json"),
    ),
    (
        "data/ppi-aluminum-cans.csv",
        include_str!("../../../templates/data/ppi-aluminum-cans.csv"),
    ),
    (
        "data/ppi-aluminum-cans.csv.meta.json",
        include_str!("../../../templates/data/ppi-aluminum-cans.csv.meta.json"),
    ),
    (
        "data/ppi-refined-sugar.csv",
        include_str!("../../../templates/data/ppi-refined-sugar.csv"),
    ),
    (
        "data/ppi-refined-sugar.csv.meta.json",
        include_str!("../../../templates/data/ppi-refined-sugar.csv.meta.json"),
    ),
    (
        "data/beauty-mascara-weekly-sales.csv",
        include_str!("../../../templates/data/beauty-mascara-weekly-sales.csv"),
    ),
    (
        "data/beauty-serum-weekly-sales.csv",
        include_str!("../../../templates/data/beauty-serum-weekly-sales.csv"),
    ),
    (
        "data/nail-core-shades-weekly-sales-synthetic.csv",
        include_str!("../../../templates/data/nail-core-shades-weekly-sales-synthetic.csv"),
    ),
    (
        "data/napa-daily-min-temperature.csv",
        include_str!("../../../templates/data/napa-daily-min-temperature.csv"),
    ),
    (
        "data/napa-daily-min-temperature.csv.meta.json",
        include_str!("../../../templates/data/napa-daily-min-temperature.csv.meta.json"),
    ),
    (
        "data/ppi-glass-containers.csv",
        include_str!("../../../templates/data/ppi-glass-containers.csv"),
    ),
    (
        "data/ppi-glass-containers.csv.meta.json",
        include_str!("../../../templates/data/ppi-glass-containers.csv.meta.json"),
    ),
    // Real estate, residential (e41).
    (
        "data/mortgage-rate-30y.csv",
        include_str!("../../../templates/data/mortgage-rate-30y.csv"),
    ),
    (
        "data/mortgage-rate-30y.csv.meta.json",
        include_str!("../../../templates/data/mortgage-rate-30y.csv.meta.json"),
    ),
    (
        "data/fhfa-house-price-index.csv",
        include_str!("../../../templates/data/fhfa-house-price-index.csv"),
    ),
    (
        "data/fhfa-house-price-index.csv.meta.json",
        include_str!("../../../templates/data/fhfa-house-price-index.csv.meta.json"),
    ),
    (
        "data/rental-vacancy-rate.csv",
        include_str!("../../../templates/data/rental-vacancy-rate.csv"),
    ),
    (
        "data/rental-vacancy-rate.csv.meta.json",
        include_str!("../../../templates/data/rental-vacancy-rate.csv.meta.json"),
    ),
    (
        "data/ppi-residential-construction-inputs.csv",
        include_str!("../../../templates/data/ppi-residential-construction-inputs.csv"),
    ),
    (
        "data/ppi-residential-construction-inputs.csv.meta.json",
        include_str!("../../../templates/data/ppi-residential-construction-inputs.csv.meta.json"),
    ),
    // End of real estate, residential.
    // Real estate, commercial (e41).
    (
        "data/fred-gs10.csv",
        include_str!("../../../templates/data/fred-gs10.csv"),
    ),
    (
        "data/fred-gs10.csv.meta.json",
        include_str!("../../../templates/data/fred-gs10.csv.meta.json"),
    ),
    (
        "data/fred-ppi-warehouse-construction.csv",
        include_str!("../../../templates/data/fred-ppi-warehouse-construction.csv"),
    ),
    (
        "data/fred-ppi-warehouse-construction.csv.meta.json",
        include_str!("../../../templates/data/fred-ppi-warehouse-construction.csv.meta.json"),
    ),
    (
        "data/us-retail-holidays.csv",
        include_str!("../../../templates/data/us-retail-holidays.csv"),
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
    fn promo_price_demand_is_registered_with_its_data() {
        let t = super::get("promo-price-demand").unwrap();
        assert!(t.text.contains("regression_arima"));
        assert!(
            super::DATA
                .iter()
                .any(|(p, _)| *p == "data/promo-price-demand.csv")
        );
    }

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
