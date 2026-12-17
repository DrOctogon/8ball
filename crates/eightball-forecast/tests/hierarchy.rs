use std::collections::BTreeMap;

use eightball_forecast::hierarchy::{Request, Structure, forecast};
use eightball_forecast::panel::PanelInput;
use eightball_forecast::reconcile::{Edge, Method};
use eightball_forecast::{Method as Fc, Options};

/// Deterministic standard normals (xorshift + Box–Muller).
fn normals(n: usize, mut state: u64) -> Vec<f64> {
    let mut u = || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        (state >> 11) as f64 / (1u64 << 53) as f64
    };
    (0..n)
        .map(|_| {
            let (a, b) = (u().max(1e-300), u());
            (-2.0 * a.ln()).sqrt() * (2.0 * std::f64::consts::PI * b).cos()
        })
        .collect()
}

/// Four shops whose noise shares a strong common shock (correlation ≈ 0.8).
fn shops() -> Vec<(String, Vec<Option<f64>>)> {
    let common = normals(96, 7);
    (0..4)
        .map(|s| {
            let own = normals(96, 100 + s);
            let v = (0..96)
                .map(|t| Some(100.0 + 10.0 * s as f64 + 8.0 * common[t] + 4.0 * own[t]))
                .collect();
            (format!("shop_{s}"), v)
        })
        .collect()
}

fn edges() -> Vec<Edge> {
    [
        ("total", "north"),
        ("total", "south"),
        ("north", "shop_0"),
        ("north", "shop_1"),
        ("south", "shop_2"),
        ("south", "shop_3"),
    ]
    .map(|(p, c)| Edge {
        parent: p.into(),
        child: c.into(),
    })
    .to_vec()
}

fn request<'a>(
    data: &'a [(String, Vec<Option<f64>>)],
    structure: Structure,
    method: Method,
    paths: usize,
) -> Request<'a> {
    Request {
        leaves: data
            .iter()
            .map(|(id, v)| PanelInput {
                id,
                values: v,
                period_hint: None,
            })
            .collect(),
        structure,
        labels: (1..=4).map(|k| format!("t+{k}")).collect(),
        method,
        level: None,
        non_negative: false,
        options: Options {
            horizon: 4,
            methods: Some(vec![Fc::SingleExponentialSmoothing]),
            period: Some(1),
            ..Options::default()
        },
        paths,
    }
}

fn spread(paths: &[Vec<f64>], k: usize) -> f64 {
    let mut col: Vec<f64> = paths.iter().map(|p| p[k]).collect();
    col.sort_by(f64::total_cmp);
    eightball_stats::percentile(&col, 0.95) - eightball_stats::percentile(&col, 0.05)
}

#[test]
fn joint_paths_keep_cross_series_dependence_and_reconcile_coherently() {
    let data = shops();
    let r = forecast(&request(
        &data,
        Structure::Tree(edges()),
        Method::MintShrink,
        2000,
    ))
    .unwrap();
    let j = r.joint.as_ref().unwrap();
    assert_eq!(j.block, 4);
    assert!(j.dates > 90);
    let get = |id: &str| r.reconciliation.series.iter().find(|s| s.id == id).unwrap();
    let leaves: Vec<_> = (0..4).map(|s| get(&format!("shop_{s}"))).collect();
    // Coherent for the point forecast and for every scenario row.
    for k in 0..4 {
        let sum: f64 = leaves.iter().map(|l| l.forecast[k]).sum();
        assert!((get("total").forecast[k] - sum).abs() < 1e-9);
    }
    for (p, row) in get("total").paths.iter().enumerate() {
        let sum: f64 = leaves.iter().map(|l| l.paths[p][0]).sum();
        assert!((row[0] - sum).abs() < 1e-9);
    }
    // Shared dates keep the common shock: the total is far more uncertain than independent
    // leaves would imply (sum of independently shuffled leaf paths).
    let independent: Vec<Vec<f64>> = (0..2000)
        .map(|p| {
            vec![
                (0..4)
                    .map(|s| leaves[s].paths[(p * (2 * s + 1) + 7 * s) % 2000][0])
                    .sum(),
            ]
        })
        .collect();
    let (joint, indep) = (spread(&get("total").paths, 0), spread(&independent, 0));
    assert!(joint > 1.3 * indep, "joint {joint} vs independent {indep}");
    // MinT residuals are time-aligned: every node gets the same window.
    assert_eq!(r.nodes.len(), 7);
    assert!(r.notes.iter().any(|n| n.contains("same dates")));
}

/// Joint residual blocks must be centred: simple exponential smoothing lags a trend, so its
/// residuals have a positive mean that would lift every path above the forecast.
#[test]
fn joint_path_means_match_point_forecasts() {
    let data: Vec<_> = shops()
        .into_iter()
        .map(|(id, v)| {
            let v = v
                .iter()
                .enumerate()
                .map(|(t, x)| x.map(|x| x + 2.0 * t as f64))
                .collect();
            (id, v)
        })
        .collect();
    let r = forecast(&request(
        &data,
        Structure::Tree(edges()),
        Method::BottomUp,
        2000,
    ))
    .unwrap();
    for s in &r.reconciliation.series {
        let n = s.paths.len() as f64;
        for k in 0..4 {
            let mean = s.paths.iter().map(|p| p[k]).sum::<f64>() / n;
            let sd = (s.paths.iter().map(|p| (p[k] - mean).powi(2)).sum::<f64>() / n).sqrt();
            assert!(
                (mean - s.forecast[k]).abs() < 4.0 * sd / n.sqrt(),
                "{} lead {}: path mean − forecast {} vs Monte Carlo SE {}",
                s.id,
                k + 1,
                mean - s.forecast[k],
                sd / n.sqrt()
            );
        }
    }
}

#[test]
fn nested_keys_build_a_tree_and_support_top_down() {
    let data = shops();
    let values: BTreeMap<String, BTreeMap<String, String>> = data
        .iter()
        .enumerate()
        .map(|(i, (id, _))| {
            let region = if i < 2 { "north" } else { "south" };
            (
                id.clone(),
                BTreeMap::from([
                    ("region".to_string(), region.to_string()),
                    ("shop".to_string(), id.clone()),
                ]),
            )
        })
        .collect();
    let keys = vec!["region".to_string(), "shop".to_string()];
    let r = forecast(&request(
        &data,
        Structure::Keys {
            keys: keys.clone(),
            values: values.clone(),
            crossed: false,
        },
        Method::TopDown,
        0,
    ))
    .unwrap();
    let ids: Vec<&str> = r
        .reconciliation
        .series
        .iter()
        .map(|s| s.id.as_str())
        .collect();
    assert!(
        ids.contains(&"total") && ids.contains(&"region=north"),
        "{ids:?}"
    );
    assert!(r.joint.is_none() && r.reconciliation.interval.is_none());
}

#[test]
fn crossed_keys_build_grouped_aggregates() {
    let data = shops();
    let values: BTreeMap<String, BTreeMap<String, String>> = data
        .iter()
        .enumerate()
        .map(|(i, (id, _))| {
            let region = if i % 2 == 0 { "north" } else { "south" };
            let product = if i < 2 { "a" } else { "b" };
            (
                id.clone(),
                BTreeMap::from([
                    ("region".to_string(), region.to_string()),
                    ("product".to_string(), product.to_string()),
                ]),
            )
        })
        .collect();
    let keys = vec!["region".to_string(), "product".to_string()];
    let r = forecast(&request(
        &data,
        Structure::Keys {
            keys,
            values,
            crossed: true,
        },
        Method::WlsStruct,
        200,
    ))
    .unwrap();
    // 4 leaves + total + 2 regions + 2 products.
    assert_eq!(r.reconciliation.series.len(), 9);
    let get = |id: &str| r.reconciliation.series.iter().find(|s| s.id == id).unwrap();
    for k in 0..4 {
        let regions = get("region=north").forecast[k] + get("region=south").forecast[k];
        let products = get("product=a").forecast[k] + get("product=b").forecast[k];
        assert!((regions - get("total").forecast[k]).abs() < 1e-9);
        assert!((products - get("total").forecast[k]).abs() < 1e-9);
    }
    assert!(get("total").lower.is_some());
}

#[test]
fn data_rows_for_parent_nodes_are_ignored_with_a_note() {
    let mut data = shops();
    data.push(("north".into(), data[0].1.clone()));
    let r = forecast(&request(
        &data,
        Structure::Tree(edges()),
        Method::BottomUp,
        0,
    ))
    .unwrap();
    assert!(
        r.notes
            .iter()
            .any(|n| n.contains("north") && n.contains("ignored"))
    );
    let get = |id: &str| {
        r.reconciliation
            .series
            .iter()
            .find(|s| s.id == id)
            .unwrap()
            .forecast[0]
    };
    assert!((get("north") - get("shop_0") - get("shop_1")).abs() < 1e-9);
}

#[test]
fn hierarchy_inputs_are_validated() {
    let mut data = shops();
    data.push(("stray".into(), data[0].1.clone()));
    let err = forecast(&request(
        &data,
        Structure::Tree(edges()),
        Method::BottomUp,
        0,
    ))
    .unwrap_err();
    assert!(err.contains("'stray' is not a leaf"), "{err}");
    let mut data = shops();
    data[1].1.pop();
    assert!(
        forecast(&request(
            &data,
            Structure::Tree(edges()),
            Method::BottomUp,
            0
        ))
        .unwrap_err()
        .contains("same time grid")
    );
}

/// Two shops phasing out (declining to zero) and two steady low-volume shops: trend
/// forecasts of the declining shops cross zero. Returns 48 periods of history and the
/// following 6 as actuals.
type Leaves = Vec<(String, Vec<Option<f64>>)>;

fn phase_out_shops() -> (Leaves, Vec<Vec<f64>>) {
    let full: Vec<Vec<f64>> = (0..4)
        .map(|s| {
            let noise = normals(54, 300 + s);
            (0..54)
                .map(|t| {
                    let level = if s < 2 {
                        12.0 - 0.3 * t as f64 * (1.0 + 0.2 * s as f64)
                    } else {
                        4.0 + s as f64
                    };
                    (level + 1.5 * noise[t]).max(0.0)
                })
                .collect()
        })
        .collect();
    let history = full
        .iter()
        .enumerate()
        .map(|(s, v)| {
            (
                format!("shop_{s}"),
                v[..48].iter().map(|x| Some(*x)).collect(),
            )
        })
        .collect();
    (history, full.iter().map(|v| v[48..].to_vec()).collect())
}

/// Accuracy impact of `non_negative` (reported in docs/guide/forecast.md): mean RMSE and MASE over all
/// seven nodes on the 6 held-out periods, before and after the constraint.
#[test]
fn non_negative_reconciliation_accuracy_on_phase_out_fixture() {
    let (data, actual) = phase_out_shops();
    let tree = |id: &str| -> Vec<usize> {
        match id {
            "total" => vec![0, 1, 2, 3],
            "north" => vec![0, 1],
            "south" => vec![2, 3],
            s => vec![s["shop_".len()..].parse().unwrap()],
        }
    };
    let history =
        |id: &str, t: usize| -> f64 { tree(id).iter().map(|&s| data[s].1[t].unwrap()).sum() };
    let score = |r: &eightball_forecast::hierarchy::HierarchyForecast| -> (f64, f64, f64) {
        let (mut rmse, mut mase, mut sse) = (0.0, 0.0, 0.0);
        for s in &r.reconciliation.series {
            let truth: Vec<f64> = (0..6)
                .map(|k| tree(&s.id).iter().map(|&l| actual[l][k]).sum())
                .collect();
            let se: f64 = (0..6).map(|k| (s.forecast[k] - truth[k]).powi(2)).sum();
            let scale = (1..48)
                .map(|t| (history(&s.id, t) - history(&s.id, t - 1)).abs())
                .sum::<f64>()
                / 47.0;
            sse += se;
            rmse += (se / 6.0).sqrt() / 7.0;
            mase += (0..6)
                .map(|k| (s.forecast[k] - truth[k]).abs())
                .sum::<f64>()
                / 6.0
                / scale
                / 7.0;
        }
        (rmse, mase, sse)
    };
    for method in [Method::Ols, Method::MintShrink] {
        let mut req = request(&data, Structure::Tree(edges()), method, 500);
        req.labels = (1..=6).map(|k| format!("t+{k}")).collect();
        req.options.horizon = 6;
        req.options.methods = Some(vec![Fc::DoubleExponentialSmoothing]);
        let free = forecast(&req).unwrap();
        req.non_negative = true;
        let constrained = forecast(&req).unwrap();
        assert!(
            free.reconciliation
                .series
                .iter()
                .any(|s| s.forecast.iter().any(|v| *v < 0.0)),
            "fixture must cross zero"
        );
        for s in &constrained.reconciliation.series {
            assert!(
                s.forecast
                    .iter()
                    .chain(s.paths.iter().flatten())
                    .all(|v| *v >= 0.0)
            );
            assert!(s.lower.as_ref().unwrap().iter().all(|v| *v >= 0.0));
        }
        let get = |id: &str| {
            constrained
                .reconciliation
                .series
                .iter()
                .find(|s| s.id == id)
                .unwrap()
        };
        for k in 0..6 {
            let sum: f64 = (0..4).map(|s| get(&format!("shop_{s}")).forecast[k]).sum();
            assert!((get("total").forecast[k] - sum).abs() < 1e-9);
        }
        let (before, after) = (score(&free), score(&constrained));
        println!(
            "{}: RMSE {:.3} -> {:.3}, MASE {:.3} -> {:.3}",
            method.name(),
            before.0,
            after.0,
            before.1,
            after.1
        );
        if method == Method::Ols {
            // Projection onto a convex set holding the (non-negative, coherent) truth.
            assert!(after.2 <= before.2);
        }
    }
}
