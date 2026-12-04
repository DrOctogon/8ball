//! Shipped inventory and pricing templates against analytic optima (v1.1 templates).

use std::collections::BTreeMap;

use eightball_model::io;
use eightball_opt::{OptOptions, optimize};

fn template(name: &str) -> eightball_model::Model {
    let path = format!(
        "{}/../../templates/{name}.8ball.yaml",
        env!("CARGO_MANIFEST_DIR")
    );
    io::from_yaml_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn best(name: &str) -> (BTreeMap<String, f64>, f64, Vec<f64>) {
    let r = optimize(&template(name), &OptOptions::default()).unwrap();
    let c = r.best_candidate().unwrap();
    assert!(c.feasible, "{name} infeasible");
    (c.decisions.clone(), c.objectives[0], c.requirements.clone())
}

/// Standard normal quantiles Φ⁻¹(0.95) and Φ⁻¹(0.6).
const Z_95: f64 = 1.644_853_6;
const Z_60: f64 = 0.253_347_1;

#[test]
fn reorder_point_finds_the_normal_quantile_safety_stock() {
    let (d, _, req) = best("reorder-point");
    let ss = d["safety_stock"];
    // z₀.₉₅ σ = 131.6; grid step 2 and 4,000 common draws.
    assert!((ss - Z_95 * 80.0).abs() <= 6.0, "safety stock {ss}");
    assert!(req[0] <= 0.05);
}

#[test]
fn segment_prices_match_the_uniform_wtp_optimum() {
    let (d, _, _) = best("segment-pricing");
    // p* = (b + c) / 2 for each segment.
    assert!((d["business_price"] - 190.0).abs() < 1.0, "{d:?}");
    assert!((d["leisure_price"] - 115.0).abs() < 1.0, "{d:?}");
}

#[test]
fn seat_protection_matches_littlewoods_rule() {
    let (d, _, _) = best("seat-protection");
    // y* = μ_H + σ_H Φ⁻¹(1 − p_L/p_H) = 60 + 15 Φ⁻¹(0.6).
    let want = 60.0 + 15.0 * Z_60;
    assert!(
        (d["protect"] - want).abs() < 2.0,
        "protect {} vs {want}",
        d["protect"]
    );
}

#[test]
fn sq_policy_meets_the_fill_rate_and_beats_a_no_reorder_policy() {
    let m = template("sq-policy");
    let run = |s: f64, q: f64| {
        let decisions = BTreeMap::from([
            ("reorder_level".to_string(), s),
            ("order_qty".to_string(), q),
        ]);
        let r = eightball_sim::run(
            &m,
            &eightball_sim::RunOptions {
                decisions,
                ..Default::default()
            },
        )
        .unwrap();
        let mean = |n: &str| {
            r.outputs
                .iter()
                .find(|o| o.name == n)
                .unwrap()
                .summary
                .as_ref()
                .unwrap()
                .mean
        };
        (mean("total_cost"), mean("fill_rate"))
    };
    // Orders fire whenever stock is at or below s; an s of 0 almost never reorders in time.
    let (cost_good, fill_good) = run(200.0, 400.0);
    let (cost_bad, fill_bad) = run(0.0, 400.0);
    assert!(fill_good > 0.97 && fill_bad < 0.8, "{fill_good} {fill_bad}");
    assert!(cost_good < cost_bad);
}

#[test]
fn competitive_pricing_settles_on_matching_the_rival() {
    let (d, _, _) = best("competitive-pricing");
    assert!(d["undercut"].abs() < 2.0, "{d:?}");
}

#[test]
fn cvar_allocation_finds_the_analytic_mix() {
    // 5 + 5w − 2.0627 · √(100w² + 4(1 − w)²) = −5 at w ≈ 0.635.
    let (d, mean, req) = best("cvar-allocation");
    let w = d["risky_share"];
    assert!((w - 0.635).abs() < 0.03, "risky share {w}");
    assert!(
        (mean - (5.0 + 5.0 * w)).abs() < 0.2,
        "expected return {mean}"
    );
    assert!(
        (-5.0..-4.7).contains(&req[0]),
        "the CVaR floor binds: {}",
        req[0]
    );
}

#[test]
fn beauty_shade_range_meets_the_fill_floor_with_safety_stock_in_every_group() {
    let (d, profit, req) = best("beauty-shade-range-inventory");
    let total: f64 = d.values().sum();
    // Expected demand is 52,000; a ~80% margin buys generous safety stock in every group.
    assert!((65e3..85e3).contains(&total), "{d:?}");
    assert!(req[0] >= 0.95, "worst-group fill {}", req[0]);
    assert!((500e3..600e3).contains(&profit), "profit {profit}");
}

#[test]
fn beauty_gift_sets_build_up_to_the_sell_through_limit() {
    let (d, _, req) = best("beauty-holiday-gift-sets");
    // P(sell-through < 70%) ≤ 10% caps the build at q₀.₁(keepsake demand) / 0.7 ≈ 43,050.
    assert_eq!(d["packaging"], 2.0, "{d:?}");
    assert!((40e3..=44e3).contains(&d["build_qty"]), "{d:?}");
    assert!(req[0] <= 0.1);
}

#[test]
fn beauty_trade_promotion_trades_a_little_profit_for_a_better_tail() {
    // The grid's best mean (30% for two weeks) breaks the CVaR floor; 25% for two weeks meets it.
    let (d, profit, req) = best("beauty-trade-promotion-roi");
    assert_eq!((d["promo_depth"], d["promo_weeks"]), (0.25, 2.0), "{d:?}");
    assert!(profit > 10e3, "incremental profit {profit}");
    assert!(req[0] >= -20e3, "CVaR {}", req[0]);
}

#[test]
fn beauty_marketing_mix_cuts_tiktok_to_meet_the_cvar_floor() {
    // Mean alone puts ≈ 34% into TikTok with CVaR ≈ −270,000; the −150,000 floor binds.
    let (d, mean, req) = best("beauty-influencer-marketing-mix");
    let tiktok = d["share_tiktok"];
    assert!((0.15..0.30).contains(&tiktok), "{d:?}");
    let sampling = 1.0 - d.values().sum::<f64>();
    assert!(sampling > 0.05, "{d:?}");
    assert!((0.85e6..0.98e6).contains(&mean), "mean {mean}");
    assert!((-150e3..-130e3).contains(&req[0]), "CVaR {}", req[0]);
}

#[test]
fn beauty_ingredient_cost_fixes_fragrance_before_hedging_euros() {
    // The fixed-price contract costs ≈ 0.5% over the forecast, the forward ≈ 3%: the CVaR floor
    // is met by fixing all fragrance spend and hedging half of the euros.
    let m = template("beauty-ingredient-cost-risk");
    let opts = OptOptions {
        base_dir: Some(format!("{}/../../templates", env!("CARGO_MANIFEST_DIR")).into()),
        ..Default::default()
    };
    let r = optimize(&m, &opts).unwrap();
    let c = r.best_candidate().unwrap();
    assert!(c.feasible);
    assert_eq!(
        (
            c.decisions["fragrance_fixed_share"],
            c.decisions["fx_hedge_ratio"]
        ),
        (1.0, 0.5),
        "{:?}",
        c.decisions
    );
}
