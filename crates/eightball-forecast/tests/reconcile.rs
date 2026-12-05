use eightball_forecast::reconcile::{
    Aggregate, BottomUpRequest, Edge, LeafForecast, Method, ReconcileRequest, bottom_up, reconcile,
};

fn leaf(id: &str, forecast: Vec<f64>, paths: Vec<Vec<f64>>) -> LeafForecast {
    LeafForecast {
        id: id.into(),
        labels: vec!["2027-01".into(), "2027-02".into()],
        forecast,
        paths,
        residuals: vec![],
    }
}

fn request() -> BottomUpRequest {
    BottomUpRequest {
        hierarchy: vec![
            Edge {
                parent: "total".into(),
                child: "north".into(),
            },
            Edge {
                parent: "total".into(),
                child: "south".into(),
            },
            Edge {
                parent: "north".into(),
                child: "shop_a".into(),
            },
            Edge {
                parent: "north".into(),
                child: "shop_b".into(),
            },
            Edge {
                parent: "south".into(),
                child: "shop_c".into(),
            },
        ],
        series: vec![
            leaf(
                "shop_a",
                vec![10., 20.],
                vec![vec![0., 10.], vec![20., 30.]],
            ),
            leaf("shop_b", vec![5., 6.], vec![vec![10., 8.], vec![0., 4.]]),
            leaf("shop_c", vec![1., 2.], vec![vec![1., 2.], vec![3., 4.]]),
        ],
        method: Default::default(),
        level: None,
        aggregates: vec![],
        non_negative: false,
        interval: 0.8,
    }
}

#[test]
fn bottom_up_matches_exact_totals_and_joint_scenarios_at_every_level() {
    let r = bottom_up(&request()).unwrap();
    assert_eq!(r.labels, ["2027-01", "2027-02"]);
    let get = |id: &str| r.series.iter().find(|s| s.id == id).unwrap();
    assert_eq!(get("north").forecast, [15., 26.]);
    assert_eq!(get("south").forecast, [1., 2.]);
    assert_eq!(get("total").forecast, [16., 28.]);
    assert_eq!(get("north").paths, [vec![10., 18.], vec![20., 34.]]);
    assert_eq!(get("total").paths, [vec![11., 20.], vec![23., 38.]]);
    assert_eq!(get("shop_a").forecast, [10., 20.]);
    // Linear empirical percentiles of total paths; never sum marginal quantiles.
    assert!((get("total").lower.as_ref().unwrap()[0] - 12.2).abs() < 1e-12);
    assert!((get("total").upper.as_ref().unwrap()[0] - 21.8).abs() < 1e-12);
    let marginal_lower: f64 = ["shop_a", "shop_b", "shop_c"]
        .iter()
        .map(|id| get(id).lower.as_ref().unwrap()[0])
        .sum();
    assert!((marginal_lower - get("total").lower.as_ref().unwrap()[0]).abs() > 1.);
    for parent in r.series.iter().filter(|s| !s.children.is_empty()) {
        for k in 0..r.labels.len() {
            assert_eq!(
                parent.forecast[k],
                parent
                    .children
                    .iter()
                    .map(|c| get(c).forecast[k])
                    .sum::<f64>()
            );
            for row in 0..2 {
                assert_eq!(
                    parent.paths[row][k],
                    parent
                        .children
                        .iter()
                        .map(|c| get(c).paths[row][k])
                        .sum::<f64>()
                );
            }
        }
    }
}

#[test]
fn point_only_inputs_get_no_fabricated_intervals_and_order_is_deterministic() {
    let mut req = request();
    for s in &mut req.series {
        s.paths.clear();
    }
    let a = bottom_up(&req).unwrap();
    assert!(
        a.series
            .iter()
            .all(|s| s.lower.is_none() && s.upper.is_none() && s.paths.is_empty())
    );
    req.series.reverse();
    req.hierarchy.reverse();
    assert_eq!(
        serde_json::to_value(a).unwrap(),
        serde_json::to_value(bottom_up(&req).unwrap()).unwrap()
    );
}

#[test]
fn forests_and_deep_hierarchies_are_iterative_and_do_not_mix_roots() {
    let mut hierarchy = vec![Edge {
        parent: "level_0".into(),
        child: "leaf".into(),
    }];
    for i in 1..1000 {
        hierarchy.push(Edge {
            parent: format!("level_{i}"),
            child: format!("level_{}", i - 1),
        });
    }
    hierarchy.push(Edge {
        parent: "other_root".into(),
        child: "other_leaf".into(),
    });
    let req = BottomUpRequest {
        hierarchy,
        series: vec![
            leaf("leaf", vec![7., 9.], vec![]),
            leaf("other_leaf", vec![100., 200.], vec![]),
        ],
        method: Default::default(),
        level: None,
        aggregates: vec![],
        non_negative: false,
        interval: 0.95,
    };
    let result = bottom_up(&req).unwrap();
    assert_eq!(result.series.len(), 1003);
    assert_eq!(
        result
            .series
            .iter()
            .find(|s| s.id == "level_999")
            .unwrap()
            .forecast,
        [7., 9.]
    );
    assert_eq!(
        result
            .series
            .iter()
            .find(|s| s.id == "other_root")
            .unwrap()
            .forecast,
        [100., 200.]
    );
}

#[test]
fn joint_paths_cannot_amplify_small_inputs_into_unbounded_output() {
    let mut hierarchy = vec![Edge {
        parent: "level_0".into(),
        child: "leaf".into(),
    }];
    for i in 1..10_000 {
        hierarchy.push(Edge {
            parent: format!("level_{i}"),
            child: format!("level_{}", i - 1),
        });
    }
    let request = BottomUpRequest {
        hierarchy,
        series: vec![leaf("leaf", vec![1., 2.], vec![vec![1., 2.]; 1000])],
        method: Default::default(),
        level: None,
        aggregates: vec![],
        non_negative: false,
        interval: 0.95,
    };
    assert!(bottom_up(&request).unwrap_err().contains("memory budget"));
}

#[test]
fn invalid_graphs_cannot_produce_incomplete_or_double_counted_totals() {
    let original = request();
    let bad_edges = [
        Edge {
            parent: "total".into(),
            child: "north".into(),
        }, // duplicate
        Edge {
            parent: "south".into(),
            child: "shop_a".into(),
        }, // two parents
        Edge {
            parent: "shop_a".into(),
            child: "total".into(),
        }, // cycle
        Edge {
            parent: "total".into(),
            child: "total".into(),
        }, // self edge
        Edge {
            parent: " ".into(),
            child: "new".into(),
        },
    ];
    for edge in bad_edges {
        let mut req = original.clone();
        req.hierarchy.push(edge);
        assert!(bottom_up(&req).is_err(), "{:?}", req.hierarchy);
    }
    let mut req = original.clone();
    req.hierarchy.clear();
    assert!(bottom_up(&req).is_err());
    let mut req = original.clone();
    req.series.pop();
    assert!(bottom_up(&req).unwrap_err().contains("missing"));
    let mut req = original.clone();
    req.series.push(req.series[0].clone());
    assert!(bottom_up(&req).unwrap_err().contains("duplicate"));
    let mut req = original.clone();
    req.series[0].id = "unmapped".into();
    assert!(bottom_up(&req).is_err());
    let mut req = original;
    req.series[0].id = "north".into();
    assert!(bottom_up(&req).is_err());
}

#[test]
fn inconsistent_axes_samples_and_nonfinite_values_are_rejected() {
    let original = request();
    for mutation in 0..12 {
        let mut req = original.clone();
        match mutation {
            0 => req.series[0].labels[0] = "2026-12".into(),
            1 => req.series[0].forecast.pop().map(|_| ()).unwrap(),
            2 => {
                req.series[0].paths.pop();
            }
            3 => req.series[0].paths[0] = vec![1.],
            4 => req.series[0].forecast[0] = f64::NAN,
            5 => req.series[0].paths[0][0] = f64::INFINITY,
            6 => req.series[0].paths.clear(),
            7 => req.interval = 1.,
            8 => {
                for s in &mut req.series {
                    s.labels[1] = s.labels[0].clone();
                }
            }
            9 => {
                for s in &mut req.series {
                    s.forecast[0] = f64::MAX;
                }
            }
            10 => req.series[0].paths = vec![vec![-f64::MAX, 1.], vec![f64::MAX, 1.]],
            _ => req.interval = f64::NAN,
        }
        assert!(bottom_up(&req).is_err(), "mutation {mutation}");
    }
}

fn oracle() -> serde_json::Value {
    serde_json::from_str(include_str!("../../../oracles/fixtures/reconcile.json")).unwrap()
}

fn oracle_request(method: Method, level: Option<usize>) -> ReconcileRequest {
    let o = oracle();
    ReconcileRequest {
        hierarchy: serde_json::from_value(o["hierarchy"].clone()).unwrap(),
        series: serde_json::from_value(o["series"].clone()).unwrap(),
        interval: 0.9,
        method,
        level,
        aggregates: vec![],
        non_negative: false,
    }
}

/// Every method matches dense numpy formulas (oracles/gen_reconcile.py) at every node, for
/// point forecasts and for each joint scenario row.
#[test]
fn every_method_matches_the_numpy_reference_fixture() {
    let o = oracle();
    let nodes: Vec<String> = serde_json::from_value(o["nodes"].clone()).unwrap();
    for (method, level, key) in [
        (Method::Ols, None, "ols"),
        (Method::WlsStruct, None, "wls_struct"),
        (Method::WlsVar, None, "wls_var"),
        (Method::MintShrink, None, "mint_shrink"),
        (Method::TopDown, None, "top_down"),
        (Method::MiddleOut, Some(1), "middle_out"),
    ] {
        let r = reconcile(&oracle_request(method, level)).unwrap();
        assert_eq!(r.method, key);
        let want = &o["expected"][key];
        for (i, id) in nodes.iter().enumerate() {
            let got = r.series.iter().find(|s| &s.id == id).unwrap();
            for k in 0..2 {
                let w = want["forecast"][i][k].as_f64().unwrap();
                assert!(
                    (got.forecast[k] - w).abs() < 1e-9,
                    "{key} {id} {k}: {} vs {w}",
                    got.forecast[k]
                );
                for row in 0..3 {
                    let w = want["paths"][i][row][k].as_f64().unwrap();
                    assert!(
                        (got.paths[row][k] - w).abs() < 1e-9,
                        "{key} {id} path {row}"
                    );
                }
            }
            assert!(got.base.is_some());
        }
    }
}

#[test]
fn shrinkage_intensity_matches_the_reference() {
    let o = oracle();
    let series: Vec<LeafForecast> = serde_json::from_value(o["series"].clone()).unwrap();
    let res: Vec<Vec<f64>> = series.iter().map(|s| s.residuals.clone()).collect();
    let (_, lambda) = eightball_forecast::reconcile::shrink_covariance(&res);
    assert!((lambda - o["shrink_lambda"].as_f64().unwrap()).abs() < 1e-12);
}

fn two_leaf(total: f64, a: f64, b: f64, method: Method) -> ReconcileRequest {
    let node = |id: &str, v: f64| LeafForecast {
        id: id.into(),
        labels: vec!["t".into()],
        forecast: vec![v],
        ..LeafForecast::default()
    };
    ReconcileRequest {
        hierarchy: vec![
            Edge {
                parent: "T".into(),
                child: "A".into(),
            },
            Edge {
                parent: "T".into(),
                child: "B".into(),
            },
        ],
        series: vec![node("T", total), node("A", a), node("B", b)],
        interval: 0.95,
        method,
        level: None,
        aggregates: vec![],
        non_negative: false,
    }
}

#[test]
fn hand_computed_two_leaf_adjustments() {
    let get = |m: Method| {
        let r = reconcile(&two_leaf(10.0, 4.0, 5.0, m)).unwrap();
        ["T", "A", "B"].map(|id| r.series.iter().find(|s| s.id == id).unwrap().forecast[0])
    };
    // OLS spreads the discrepancy (10 − 9 = 1) equally over the three nodes.
    let close = |a: [f64; 3], b: [f64; 3]| a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-12);
    assert!(close(
        get(Method::Ols),
        [10.0 - 1.0 / 3.0, 4.0 + 1.0 / 3.0, 5.0 + 1.0 / 3.0]
    ));
    // WLS structural weights 2:1:1 → adjustments −0.5, +0.25, +0.25.
    assert!(close(get(Method::WlsStruct), [9.5, 4.25, 5.25]));
    // Top-down keeps the total and splits it 4:5.
    assert!(close(get(Method::TopDown), [10.0, 40.0 / 9.0, 50.0 / 9.0]));
}

#[test]
fn projection_and_proportion_inputs_are_validated() {
    // Non-bottom-up methods need a base forecast for every node.
    let mut r = two_leaf(10.0, 4.0, 5.0, Method::Ols);
    r.series.remove(0);
    assert!(
        reconcile(&r)
            .unwrap_err()
            .contains("missing base forecast 'T'")
    );
    // Bottom-up still refuses parent forecasts.
    let r = two_leaf(10.0, 4.0, 5.0, Method::BottomUp);
    assert!(reconcile(&r).unwrap_err().contains("not a hierarchy leaf"));
    // Proportions need positive sibling totals and non-negative values.
    assert!(
        reconcile(&two_leaf(10.0, 0.0, 0.0, Method::TopDown))
            .unwrap_err()
            .contains("sum to zero")
    );
    assert!(
        reconcile(&two_leaf(10.0, -1.0, 5.0, Method::TopDown))
            .unwrap_err()
            .contains("non-negative")
    );
    // Middle-out needs a level inside the hierarchy.
    assert!(
        reconcile(&two_leaf(10.0, 4.0, 5.0, Method::MiddleOut))
            .unwrap_err()
            .contains("level")
    );
    let mut r = two_leaf(10.0, 4.0, 5.0, Method::MiddleOut);
    r.level = Some(3);
    assert!(reconcile(&r).unwrap_err().contains("deeper"));
    // Variance and shrinkage weights need residuals.
    assert!(
        reconcile(&two_leaf(10.0, 4.0, 5.0, Method::WlsVar))
            .unwrap_err()
            .contains("residuals")
    );
    assert!(
        reconcile(&two_leaf(10.0, 4.0, 5.0, Method::MintShrink))
            .unwrap_err()
            .contains("residuals")
    );
}

fn grouped(method: Method) -> ReconcileRequest {
    let g = &oracle()["grouped"];
    ReconcileRequest {
        hierarchy: vec![],
        aggregates: serde_json::from_value(g["aggregates"].clone()).unwrap(),
        non_negative: false,
        series: serde_json::from_value(g["series"].clone()).unwrap(),
        interval: 0.9,
        method,
        level: None,
    }
}

/// Region × product totals: every leaf sits under two aggregates, so this is not a tree.
#[test]
fn grouped_structures_match_the_numpy_reference_and_stay_coherent() {
    let o = oracle();
    let nodes: Vec<String> = serde_json::from_value(o["grouped"]["nodes"].clone()).unwrap();
    for (method, key) in [
        (Method::Ols, "ols"),
        (Method::WlsStruct, "wls_struct"),
        (Method::MintShrink, "mint_shrink"),
    ] {
        let r = reconcile(&grouped(method)).unwrap();
        let get = |id: &str| r.series.iter().find(|s| s.id == id).unwrap();
        for (i, id) in nodes.iter().enumerate() {
            for k in 0..2 {
                let w = o["grouped"]["expected"][key][i][k].as_f64().unwrap();
                assert!((get(id).forecast[k] - w).abs() < 1e-9, "{key} {id}");
            }
        }
        for k in 0..2 {
            let leaves = ["n_a", "n_b", "s_a", "s_b"].map(|l| get(l).forecast[k]);
            let total = leaves.iter().sum::<f64>();
            assert!((get("total").forecast[k] - total).abs() < 1e-9);
            assert!((get("prod_a").forecast[k] - leaves[0] - leaves[2]).abs() < 1e-9);
            assert!((get("north").forecast[k] - leaves[0] - leaves[1]).abs() < 1e-9);
        }
        assert_eq!(get("north").children, ["n_a", "n_b"]);
    }
    // Bottom-up needs only the leaves.
    let mut r = grouped(Method::BottomUp);
    r.series
        .retain(|s| s.id.contains('_') && s.id != "prod_a" && s.id != "prod_b");
    let out = reconcile(&r).unwrap();
    let get = |id: &str| out.series.iter().find(|s| s.id == id).unwrap().forecast[0];
    assert!((get("prod_b") - get("n_b") - get("s_b")).abs() < 1e-12);
}

#[test]
fn grouped_structures_reject_tree_only_methods_and_bad_aggregates() {
    assert!(
        reconcile(&grouped(Method::TopDown))
            .unwrap_err()
            .contains("needs a tree")
    );
    let mut r = grouped(Method::Ols);
    r.aggregates.push(Aggregate {
        id: "again".into(),
        leaves: vec!["n_b".into(), "n_a".into()],
    });
    assert!(reconcile(&r).unwrap_err().contains("same leaves"));
    let mut r = grouped(Method::Ols);
    r.aggregates.push(Aggregate {
        id: "nested".into(),
        leaves: vec!["north".into(), "s_a".into()],
    });
    assert!(
        reconcile(&r)
            .unwrap_err()
            .contains("both a leaf and an aggregate")
    );
    let mut r = grouped(Method::Ols);
    r.hierarchy = vec![Edge {
        parent: "x".into(),
        child: "y".into(),
    }];
    assert!(reconcile(&r).unwrap_err().contains("not both"));
}

fn nonneg_oracle() -> serde_json::Value {
    serde_json::from_str(include_str!(
        "../../../oracles/fixtures/reconcile_nonneg.json"
    ))
    .unwrap()
}

fn nonneg_request(method: Method, non_negative: bool) -> ReconcileRequest {
    let o = nonneg_oracle();
    ReconcileRequest {
        hierarchy: serde_json::from_value(o["hierarchy"].clone()).unwrap(),
        series: serde_json::from_value(o["series"].clone()).unwrap(),
        interval: 0.9,
        method,
        level: None,
        aggregates: vec![],
        non_negative,
    }
}

/// Every reconciled value is ≥ 0 and every parent equals the sum of its children, for the
/// point forecast and every scenario row.
fn assert_nonnegative_and_coherent(r: &eightball_forecast::reconcile::Reconciliation) {
    let get = |id: &str| r.series.iter().find(|s| s.id == id).unwrap();
    for s in &r.series {
        assert!(
            s.forecast
                .iter()
                .chain(s.paths.iter().flatten())
                .all(|v| *v >= 0.0),
            "{} {}",
            r.method,
            s.id
        );
        if s.children.is_empty() {
            continue;
        }
        for k in 0..s.forecast.len() {
            let sum: f64 = s.children.iter().map(|c| get(c).forecast[k]).sum();
            assert!((s.forecast[k] - sum).abs() < 1e-9);
            for (row, path) in s.paths.iter().enumerate() {
                let sum: f64 = s.children.iter().map(|c| get(c).paths[row][k]).sum();
                assert!((path[k] - sum).abs() < 1e-9);
            }
        }
    }
}

/// Projection methods with `non_negative` solve min (ŷ − Sb)ᵀW⁻¹(ŷ − Sb) s.t. b ≥ 0 and match
/// scipy.optimize.nnls on the whitened problem (oracles/gen_reconcile_nonneg.py).
#[test]
fn non_negative_projection_matches_the_scipy_nnls_fixture() {
    let o = nonneg_oracle();
    assert!(o["unconstrained_negative_values"].as_u64().unwrap() > 0);
    let nodes: Vec<String> = serde_json::from_value(o["nodes"].clone()).unwrap();
    for key in ["ols", "wls_struct", "wls_var", "mint_shrink"] {
        let method: Method = serde_json::from_value(serde_json::json!(key)).unwrap();
        let free = reconcile(&nonneg_request(method, false)).unwrap();
        assert!(
            free.series.iter().any(|s| s
                .forecast
                .iter()
                .chain(s.paths.iter().flatten())
                .any(|v| *v < 0.0)),
            "{key}: the fixture must go negative without the constraint"
        );
        let r = reconcile(&nonneg_request(method, true)).unwrap();
        assert_nonnegative_and_coherent(&r);
        assert!(r.notes.iter().any(|n| n.starts_with("Non-negative")));
        let want = &o["expected"][key];
        for (i, id) in nodes.iter().enumerate() {
            let got = r.series.iter().find(|s| &s.id == id).unwrap();
            for k in 0..3 {
                let w = want["forecast"][i][k].as_f64().unwrap();
                assert!(
                    (got.forecast[k] - w).abs() < 1e-8,
                    "{key} {id} {k}: {} vs {w}",
                    got.forecast[k]
                );
                for row in 0..4 {
                    let w = want["paths"][i][row][k].as_f64().unwrap();
                    assert!(
                        (got.paths[row][k] - w).abs() < 1e-8,
                        "{key} {id} path {row}"
                    );
                }
            }
        }
    }
}

#[test]
fn non_negative_sets_negative_leaves_to_zero_for_bottom_up_and_proportions() {
    let mut req = request();
    req.series[1].forecast = vec![-3.0, 6.0];
    req.series[2].paths = vec![vec![-1.0, 2.0], vec![3.0, -4.0]];
    req.non_negative = true;
    let r = reconcile(&req).unwrap();
    assert_nonnegative_and_coherent(&r);
    let get = |id: &str| r.series.iter().find(|s| s.id == id).unwrap();
    assert_eq!(get("shop_b").forecast, [0.0, 6.0]);
    assert_eq!(get("north").forecast, [10.0, 26.0]);
    assert_eq!(get("shop_c").paths, [[0.0, 2.0], [3.0, 0.0]]);
    // A negative top-down anchor would split into negative leaves; they are zeroed.
    let mut r = two_leaf(-2.0, 4.0, 5.0, Method::TopDown);
    r.non_negative = true;
    let out = reconcile(&r).unwrap();
    assert_nonnegative_and_coherent(&out);
    assert!(out.series.iter().all(|s| s.forecast == [0.0]));
}

/// The constraint is a projection onto a convex set holding every non-negative coherent
/// truth, so with OLS weights it never increases the summed squared error over all nodes.
#[test]
fn non_negative_ols_never_increases_squared_error_against_nonnegative_truth() {
    let mut req = two_leaf(1.0, -2.0, 0.5, Method::Ols);
    let truth = [1.5, 0.0, 1.5]; // T, A, B
    let sse = |r: &eightball_forecast::reconcile::Reconciliation| -> f64 {
        ["T", "A", "B"]
            .iter()
            .zip(truth)
            .map(|(id, y)| (r.series.iter().find(|s| s.id == *id).unwrap().forecast[0] - y).powi(2))
            .sum()
    };
    let free = reconcile(&req).unwrap();
    req.non_negative = true;
    let constrained = reconcile(&req).unwrap();
    assert_nonnegative_and_coherent(&constrained);
    assert!(sse(&constrained) <= sse(&free));
    // Hand check: with A bound at 0, B minimises (1 − B)² + (0.5 − B)² → B = 0.75.
    let get = |id: &str| {
        constrained
            .series
            .iter()
            .find(|s| s.id == id)
            .unwrap()
            .forecast[0]
    };
    assert_eq!(get("A"), 0.0);
    assert!((get("B") - 0.75).abs() < 1e-12);
}

#[test]
fn non_negative_is_off_by_default_and_round_trips() {
    let r: ReconcileRequest = serde_json::from_value(serde_json::json!({
        "hierarchy": [{"parent": "T", "child": "A"}],
        "series": [{"id": "A", "labels": ["t"], "forecast": [-1.0]}]
    }))
    .unwrap();
    assert!(!r.non_negative);
    assert_eq!(reconcile(&r).unwrap().series[0].forecast, [-1.0]);
    assert!(!serde_json::to_string(&r).unwrap().contains("non_negative"));
}
