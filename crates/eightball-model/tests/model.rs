use std::path::{Path, PathBuf};

use eightball_model::{
    Distribution, Model, Param, Sampling, Severity, content_hash,
    io::{self, Format},
    json_schema, validate,
    validate::{is_valid_cell_ref, is_valid_identifier},
};

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn fixture() -> String {
    std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures_all_sections.8ball.yaml"),
    )
    .unwrap()
}

fn model_files() -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = std::fs::read_dir(repo_root().join("templates"))
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.to_string_lossy().ends_with(".8ball.yaml"))
        .collect();
    files
        .push(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures_all_sections.8ball.yaml"));
    assert!(files.len() >= 2, "expected templates and fixture");
    files
}

fn errors(m: &Model) -> Vec<String> {
    validate(m)
        .into_iter()
        .filter(|d| d.severity == Severity::Error)
        .map(|d| d.to_string())
        .collect()
}

/// Apply a YAML edit to the fixture and return validation codes.
fn codes_after(edit: impl Fn(&mut Model)) -> Vec<&'static str> {
    let mut m = io::from_yaml_str(&fixture()).unwrap();
    edit(&mut m);
    validate(&m).into_iter().map(|d| d.code).collect()
}

#[test]
fn templates_and_fixture_parse_and_validate_cleanly() {
    for f in model_files() {
        let m = io::load(&f).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(errors(&m), Vec::<String>::new(), "{}", f.display());
    }
}

#[test]
fn fixture_parses_every_section() {
    let m = io::from_yaml_str(&fixture()).unwrap();
    assert_eq!(m.settings.sampling, Sampling::LatinHypercube);
    assert_eq!(m.settings.seed, Some(999));
    assert_eq!(m.assumptions.len(), 9);
    assert!(matches!(
        m.assumptions["price"].dist,
        Some(Distribution::Normal {
            mean: Param::Expr(_),
            sd: Param::Number(_)
        })
    ));
    assert!(m.assumptions["next_year_sales"].from_forecast.is_some());
    assert_eq!(m.correlations.as_ref().unwrap().pairs.len(), 2);
    assert_eq!(m.optimize.as_ref().unwrap().objectives.len(), 2);
    let tree = m.decision_tree.as_ref().unwrap();
    assert_eq!(
        tree.criterion,
        eightball_model::TreeCriterion::CertaintyEquivalent {
            risk_tolerance: 500.0
        }
    );
    assert_eq!(
        tree.expressions(),
        [
            (
                "decision_tree.nodes.market.chance.branches.1.p".into(),
                "1 - 0.25"
            ),
            ("decision_tree.nodes.boom.end.payoff".into(), "npv"),
        ]
    );
    // Author order is preserved.
    let keys: Vec<&String> = m.formulas.keys().collect();
    assert_eq!(keys, ["discount", "revenue", "cost", "npv"]);
    assert!(matches!(
        &m.inputs["discount_by_volume"],
        eightball_model::InputValue::Table(rows) if rows.len() == 3 && rows[2] == [1000.0, 0.1]
    ));
}

#[test]
fn defaults_follow_crystal_ball() {
    let m = io::from_yaml_str("schema: 8ball/v0\nname: x\n").unwrap();
    assert_eq!(m.settings.trials, 1000);
    assert_eq!(m.settings.sampling, Sampling::MonteCarlo);
    assert_eq!(m.settings.seed, None);
}

#[test]
fn yaml_and_json_round_trip() {
    for f in model_files() {
        let m = io::load(&f).unwrap();
        let yaml = io::to_yaml_string(&m);
        assert_eq!(
            io::from_yaml_str(&yaml).unwrap(),
            m,
            "yaml round trip {}",
            f.display()
        );
        let json = io::to_json_string(&m);
        assert_eq!(
            io::from_json_str(&json).unwrap(),
            m,
            "json round trip {}",
            f.display()
        );
    }
}

#[test]
fn hash_ignores_format_and_key_order_but_not_values() {
    let m = io::from_yaml_str(&fixture()).unwrap();
    let h = content_hash(&m);
    assert_eq!(h.len(), 64);
    let via_json = io::from_json_str(&io::to_json_string(&m)).unwrap();
    assert_eq!(content_hash(&via_json), h);

    let reordered = "name: x\nschema: 8ball/v0\nsettings: { seed: 1, trials: 5 }\n";
    let ordered = "schema: 8ball/v0\nname: x\nsettings: { trials: 5, seed: 1 }\n";
    assert_eq!(
        content_hash(&io::from_yaml_str(reordered).unwrap()),
        content_hash(&io::from_yaml_str(ordered).unwrap())
    );

    let mut changed = m.clone();
    changed.settings.trials += 1;
    assert_ne!(content_hash(&changed), h);
}

#[test]
fn unknown_fields_are_rejected_with_location() {
    let err = io::from_yaml_str("schema: 8ball/v0\nname: x\nsetings: {}\n").unwrap_err();
    assert!(err.message.contains("setings"), "{}", err.message);
    assert_eq!(err.line, Some(3));

    let err = io::from_yaml_str(
        "schema: 8ball/v0\nname: x\nassumptions:\n  a:\n    dist: { type: normal, mean: 1, sdev: 2 }\n",
    )
    .unwrap_err();
    assert!(
        err.message.contains("sdev") || err.message.contains("sd"),
        "{}",
        err.message
    );
}

#[test]
fn unknown_distribution_type_is_rejected() {
    let err = io::from_yaml_str(
        "schema: 8ball/v0\nname: x\nassumptions:\n  a:\n    dist: { type: gaussian, mean: 1, sd: 2 }\n",
    )
    .unwrap_err();
    assert!(err.message.contains("gaussian"), "{}", err.message);
}

#[test]
fn generated_schema_accepts_models_and_rejects_typos() {
    let schema = json_schema();
    let validator = jsonschema::validator_for(&schema).expect("schema compiles");
    for f in model_files() {
        let m = io::load(&f).unwrap();
        let v = serde_json::to_value(&m).unwrap();
        let errs: Vec<String> = validator.iter_errors(&v).map(|e| e.to_string()).collect();
        assert!(errs.is_empty(), "{}: {errs:?}", f.display());
    }
    let bad = serde_json::json!({"schema": "8ball/v0", "name": "x", "setings": {}});
    assert!(!validator.is_valid(&bad));
    let bad_dist = serde_json::json!({
        "schema": "8ball/v0", "name": "x",
        "assumptions": {"a": {"dist": {"type": "normal", "mean": 1}}}
    });
    assert!(!validator.is_valid(&bad_dist));
}

#[test]
fn validation_catches_semantic_errors() {
    use eightball_model::*;
    type Edit = Box<dyn Fn(&mut Model)>;
    let cases: Vec<(&str, Edit)> = vec![
        ("E001", Box::new(|m| m.schema = "8ball/v9".into())),
        (
            "E002",
            Box::new(|m| {
                m.inputs.insert("AB12".into(), InputValue::Number(1.0));
            }),
        ),
        (
            "E002",
            Box::new(|m| {
                m.inputs.insert("1bad".into(), InputValue::Number(1.0));
            }),
        ),
        (
            "E003",
            Box::new(|m| {
                m.formulas.insert("UNITS".into(), "1".into());
            }),
        ),
        (
            "E004",
            Box::new(|m| {
                m.outputs.insert("nope".into(), Output::default());
            }),
        ),
        (
            "E005",
            Box::new(|m| {
                m.assumptions["units"].dist = Some(Distribution::Triangular {
                    min: 3.0.into(),
                    mode: 1.0.into(),
                    max: 2.0.into(),
                });
            }),
        ),
        (
            "E005",
            Box::new(|m| {
                m.assumptions["defects"].dist = Some(Distribution::Binomial {
                    p: 1.5.into(),
                    trials: 2.5.into(),
                });
            }),
        ),
        ("E006", Box::new(|m| m.assumptions["units"].dist = None)),
        (
            "E007",
            Box::new(|m| {
                m.assumptions["unit_cost"].truncate = Some(Bounds {
                    min: Some(5.0),
                    max: Some(1.0),
                });
            }),
        ),
        (
            "E008",
            Box::new(|m| {
                m.correlations
                    .as_mut()
                    .unwrap()
                    .pairs
                    .push(("units".into(), "units".into(), 0.5));
            }),
        ),
        (
            "E008",
            Box::new(|m| {
                m.correlations
                    .as_mut()
                    .unwrap()
                    .pairs
                    .push(("price".into(), "units".into(), 0.1));
            }),
        ),
        (
            "E008",
            Box::new(|m| {
                m.correlations
                    .as_mut()
                    .unwrap()
                    .pairs
                    .push(("units".into(), "ghost".into(), 1.5));
            }),
        ),
        ("E009", Box::new(|m| m.settings.trials = 0)),
        (
            "E009",
            Box::new(|m| {
                m.settings.iteration = Some(Iteration {
                    max_iterations: 0,
                    max_change: 0.001,
                    ..Iteration::default()
                })
            }),
        ),
        (
            "E009",
            Box::new(|m| {
                m.settings.iteration = Some(Iteration {
                    max_iterations: 100,
                    max_change: f64::NAN,
                    ..Iteration::default()
                })
            }),
        ),
        (
            "E009",
            Box::new(|m| {
                m.settings.iteration = Some(Iteration {
                    initial: [("ghost".to_string(), 1.0)].into(),
                    ..Iteration::default()
                })
            }),
        ),
        (
            "E010",
            Box::new(|m| {
                m.decisions.insert(
                    "bad".into(),
                    Decision::Continuous {
                        min: 2.0,
                        max: 1.0,
                        step: None,
                        initial: None,
                    },
                );
            }),
        ),
        (
            "E011",
            Box::new(|m| {
                m.optimize
                    .as_mut()
                    .unwrap()
                    .objectives
                    .push(Objective::Maximize(StatRef {
                        output: "npv".into(),
                        stat: StatKind::Percentile,
                        p: None,
                        threshold: None,
                    }));
            }),
        ),
        ("E011", Box::new(|m| m.decisions.clear())),
        (
            "E012",
            Box::new(|m| m.forecasts["sales_fc"].series = "missing".into()),
        ),
        ("E012", Box::new(|m| m.forecasts["sales_fc"].horizon = 0)),
        (
            "E012",
            // Vintages need a FRED-backed series.
            Box::new(|m| {
                m.forecasts["sales_fc"].validation = Some(Validation {
                    kind: ValidationKind::RollingWindows,
                    size: 6,
                    stride: None,
                    vintages: true,
                })
            }),
        ),
        (
            "E012",
            Box::new(|m| {
                m.forecasts["sales_fc"].validation = Some(Validation {
                    kind: ValidationKind::Holdout,
                    size: 6,
                    stride: Some(2),
                    vintages: false,
                })
            }),
        ),
        (
            "E012",
            Box::new(|m| {
                m.forecasts["sales_fc"].validation = Some(Validation {
                    kind: ValidationKind::RollingWindows,
                    size: 6,
                    stride: Some(0),
                    vintages: false,
                })
            }),
        ),
        (
            "E012",
            Box::new(|m| {
                let f = m.forecasts.get_mut("sales_fc").unwrap();
                f.validation = Some(Validation {
                    kind: ValidationKind::RollingWindows,
                    size: 6,
                    stride: None,
                    vintages: false,
                });
                f.methods = MethodSelection::List(vec![ForecastMethod::ChronosBolt]);
            }),
        ),
        (
            "E012",
            Box::new(|m| {
                let f = m.forecasts.get_mut("sales_fc").unwrap();
                f.validation = Some(Validation {
                    kind: ValidationKind::RollingWindows,
                    size: 6,
                    stride: None,
                    vintages: false,
                });
                f.events = vec![
                    serde_json::from_value(serde_json::json!({ "name": "promo", "start": 3 }))
                        .unwrap(),
                ];
            }),
        ),
        (
            "E012",
            Box::new(|m| {
                let f = m.forecasts.get_mut("sales_fc").unwrap();
                f.methods = MethodSelection::default();
                f.chronos_model = Some(eightball_model::ChronosModel::ChronosBoltSmall);
            }),
        ),
        (
            "E013",
            Box::new(|m| {
                m.grid
                    .as_mut()
                    .unwrap()
                    .cells
                    .insert("b4".into(), "units".into());
            }),
        ),
        (
            "E013",
            Box::new(|m| {
                m.grid
                    .as_mut()
                    .unwrap()
                    .cells
                    .insert("C1".into(), "ghost".into());
            }),
        ),
        (
            "E016",
            Box::new(|m| {
                m.inputs.insert("t".into(), InputValue::Table(vec![]));
            }),
        ),
        (
            "E016",
            Box::new(|m| {
                m.inputs.insert(
                    "t".into(),
                    InputValue::Table(vec![vec![1.0, 2.0], vec![3.0]]),
                );
            }),
        ),
        (
            "E016",
            Box::new(|m| {
                m.inputs
                    .insert("t".into(), InputValue::Table(vec![vec![1.0, f64::NAN]]));
            }),
        ),
        (
            "E016",
            Box::new(|m| {
                let n = |s: &str| TableCell::Node(s.into());
                m.inputs.insert(
                    "t".into(),
                    InputValue::RefTable(vec![vec![n("a"), n("b")], vec![n("c")]]),
                );
            }),
        ),
    ];
    for (code, edit) in cases {
        let codes = codes_after(edit);
        assert!(codes.contains(&code), "expected {code}, got {codes:?}");
    }
}

#[test]
fn validation_reports_all_problems_at_once() {
    let codes = codes_after(|m| {
        m.schema = "bad".into();
        m.settings.trials = 0;
        m.forecasts["sales_fc"].horizon = 0;
    });
    for c in ["E001", "E009", "E012"] {
        assert!(codes.contains(&c), "{codes:?}");
    }
}

#[test]
fn identifier_and_cell_rules() {
    for ok in ["units", "_x", "rent_per_unit", "Q1_sales", "ABCD1", "x1y"] {
        assert!(is_valid_identifier(ok), "{ok}");
    }
    for bad in ["", "1x", "a-b", "AB12", "c9", "TRUE", "false", "a b"] {
        assert!(!is_valid_identifier(bad), "{bad}");
    }
    for ok in ["A1", "C9", "AA10", "XFD1048576"] {
        assert!(is_valid_cell_ref(ok), "{ok}");
    }
    for bad in ["a1", "A0", "A", "1A", "ABCD1", "A01"] {
        assert!(!is_valid_cell_ref(bad), "{bad}");
    }
}

#[test]
fn format_from_path() {
    assert_eq!(Format::from_path(Path::new("m.8ball.json")), Format::Json);
    assert_eq!(Format::from_path(Path::new("m.8ball.yaml")), Format::Yaml);
    assert_eq!(
        Format::from_path(Path::new("m.8ball.json.age")),
        Format::Json
    );
    assert_eq!(
        Format::from_path(Path::new("m.8ball.yaml.AGE")),
        Format::Yaml
    );
}

#[test]
fn oracle_fixtures_use_model_syntax_and_cover_every_parametric_distribution() {
    let mut cases = Vec::new();
    for file in ["distributions.json", "dists_e18.json"] {
        let text =
            std::fs::read_to_string(repo_root().join("oracles/fixtures").join(file)).unwrap();
        let v: serde_json::Value = serde_json::from_str(&text).unwrap();
        cases.extend(v["cases"].as_array().unwrap().iter().cloned());
    }
    let mut kinds = std::collections::BTreeSet::new();
    for c in &cases {
        let d: Distribution = serde_json::from_value(c["dist"].clone())
            .unwrap_or_else(|e| panic!("fixture dist {} does not parse: {e}", c["dist"]));
        assert!(
            d.param_issues().is_empty(),
            "{}: {:?}",
            d.kind(),
            d.param_issues()
        );
        assert_eq!(
            c["discrete"].as_bool().unwrap(),
            d.is_discrete(),
            "{}",
            d.kind()
        );
        kinds.insert(d.kind());
    }
    // Every gallery distribution except the non-parametric ones (metalog, custom).
    let expected = [
        "normal",
        "triangular",
        "uniform",
        "lognormal",
        "beta",
        "beta_pert",
        "gamma",
        "weibull",
        "exponential",
        "logistic",
        "student_t",
        "pareto",
        "max_extreme",
        "min_extreme",
        "johnson_su",
        "kde",
        "mixture",
        "binomial",
        "poisson",
        "geometric",
        "hypergeometric",
        "negative_binomial",
        "uniform_discrete",
        "yes_no",
    ];
    for k in expected {
        assert!(kinds.contains(k), "no oracle fixture for {k}");
    }
}

#[test]
fn output_risk_is_parsed_defaulted_and_validated() {
    use eightball_model::*;
    let yaml = |risk: &str| {
        format!(
            "schema: 8ball/v0\nname: x\ninputs: {{ a: 1 }}\noutputs:\n  a: {{ risk: {risk} }}\n"
        )
    };
    let m = io::from_yaml_str(&yaml("{}")).unwrap();
    assert_eq!(
        m.outputs["a"].risk,
        Some(Risk {
            confidence: 0.95,
            tail: Tail::Lower
        })
    );
    assert!(errors(&m).is_empty());
    let m = io::from_yaml_str(&yaml("{ confidence: 0.99, tail: upper }")).unwrap();
    assert_eq!(m.outputs["a"].risk.as_ref().unwrap().tail, Tail::Upper);
    // The default tail is not written back, and outputs without risk are unchanged.
    let m = io::from_yaml_str(&yaml("{ confidence: 0.9 }")).unwrap();
    assert_eq!(
        serde_json::to_value(&m.outputs["a"]).unwrap(),
        serde_json::json!({ "risk": { "confidence": 0.9 } })
    );
    assert_eq!(
        serde_json::to_value(Output::default()).unwrap(),
        serde_json::json!({})
    );
    for bad in ["0", "1", "1.5", "-0.1", ".nan"] {
        let m = io::from_yaml_str(&yaml(&format!("{{ confidence: {bad} }}"))).unwrap();
        assert!(
            errors(&m).iter().any(|e| e.contains("E004")),
            "confidence {bad}: {:?}",
            errors(&m)
        );
    }
    assert!(io::from_yaml_str(&yaml("{ tail: sideways }")).is_err());
    assert!(io::from_yaml_str(&yaml("{ level: 0.9 }")).is_err());
}

#[test]
fn cvar_statistic_needs_risk_on_the_output() {
    let yaml = |risk: &str| {
        format!(
            "schema: 8ball/v0\nname: x\nassumptions:\n  a: {{ dist: {{ type: normal, mean: 0, sd: 1 }} }}\nformulas: {{ y: a * d }}\noutputs:\n  y: {{ {risk} }}\ndecisions:\n  d: {{ type: continuous, min: 0, max: 1 }}\noptimize:\n  objectives: [{{ maximize: {{ output: y, stat: cvar }} }}]\n  requirements: [{{ output: y, stat: cvar, op: ge, value: -1 }}]\n"
        )
    };
    assert!(
        errors(&io::from_yaml_str(&yaml("risk: {}")).unwrap()).is_empty(),
        "cvar is valid when the output declares risk"
    );
    let errs = errors(&io::from_yaml_str(&yaml("label: Y")).unwrap());
    assert_eq!(errs.len(), 2, "objective and requirement: {errs:?}");
    assert!(
        errs.iter()
            .all(|e| e.contains("E011") && e.contains("cvar needs `risk` on output 'y'")),
        "{errs:?}"
    );
}

#[test]
fn process_assumptions_parse_and_validate() {
    use eightball_model::*;
    let yaml = |timeline: &str, a: &str| {
        format!(
            "schema: 8ball/v0\nname: x\n{timeline}inputs: {{ g: 0.01 }}\nassumptions:\n  p: {a}\noutputs:\n  p: {{}}\n"
        )
    };
    let tl = "timeline: { periods: 12 }\n";
    let gbm = "{ process: { type: gbm, start: 100, drift: g, volatility: 0.05 } }";
    let m = io::from_yaml_str(&yaml(tl, gbm)).unwrap();
    assert!(errors(&m).is_empty(), "{:?}", errors(&m));
    let p = m.assumptions["p"].process.as_ref().unwrap();
    assert_eq!(p.kind(), "gbm");
    assert_eq!(
        p.params().iter().map(|(k, _)| *k).collect::<Vec<_>>(),
        ["start", "drift", "volatility"]
    );
    assert!(m.assumptions["p"].is_per_period());
    for ok in [
        "{ process: { type: mean_reverting, start: 0.03, mean: 0.04, speed: 0.2, volatility: 0.002 } }",
        "{ process: { type: jump_diffusion, start: 50, drift: 0, volatility: 0.1, jump_rate: 0.1, jump_mean: -0.2, jump_sd: 0.1 } }",
    ] {
        let m = io::from_yaml_str(&yaml(tl, ok)).unwrap();
        assert!(errors(&m).is_empty(), "{ok}: {:?}", errors(&m));
    }
    let code = |timeline: &str, a: &str| {
        let m = io::from_yaml_str(&yaml(timeline, a)).unwrap();
        validate(&m)
            .into_iter()
            .filter(|d| d.severity == Severity::Error)
            .map(|d| (d.code, d.path))
            .collect::<Vec<_>>()
    };
    assert_eq!(
        code("", gbm),
        [("E014", "assumptions.p.process".to_string())]
    );
    assert_eq!(
        code(tl, "{ process: { type: gbm, start: 100, drift: 0, volatility: 0.1 }, dist: { type: normal, mean: 0, sd: 1 } }")[0].0,
        "E006"
    );
    assert_eq!(
        code(tl, "{ process: { type: gbm, start: 100, drift: 0, volatility: 0.1 }, truncate: { min: 0 } }")[0].0,
        "E006"
    );
    for (bad, field) in [
        (
            "{ process: { type: gbm, start: 0, drift: 0, volatility: 0.1 } }",
            "start",
        ),
        (
            "{ process: { type: gbm, start: 1, drift: 0, volatility: -0.1 } }",
            "volatility",
        ),
        (
            "{ process: { type: mean_reverting, start: 1, mean: 1, speed: 0, volatility: 0.1 } }",
            "speed",
        ),
        (
            "{ process: { type: jump_diffusion, start: 1, drift: 0, volatility: 0.1, jump_rate: -1, jump_mean: 0, jump_sd: 0.1 } }",
            "jump_rate",
        ),
        (
            "{ process: { type: jump_diffusion, start: 1, drift: 0, volatility: 0.1, jump_rate: 1, jump_mean: 0, jump_sd: -0.1 } }",
            "jump_sd",
        ),
    ] {
        assert_eq!(
            code(tl, bad),
            [("E005", format!("assumptions.p.process.{field}"))],
            "{bad}"
        );
    }
    assert!(
        io::from_yaml_str(&yaml(tl, "{ process: { type: gbm, start: 1, drift: 0 } }")).is_err()
    );
    assert!(io::from_yaml_str(&yaml(tl, "{ process: { type: heston, start: 1 } }")).is_err());
}

#[test]
fn chronos_model_is_accepted_with_chronos_bolt() {
    let codes = codes_after(|m| {
        let f = m.forecasts.get_mut("sales_fc").unwrap();
        f.methods = eightball_model::MethodSelection::List(vec![
            eightball_model::ForecastMethod::ChronosBolt,
        ]);
        f.chronos_model = Some(eightball_model::ChronosModel::ChronosBoltSmall);
    });
    assert!(codes.is_empty(), "{codes:?}");
}

#[test]
fn chronos_2_small_takes_regressors_and_at_most_672_periods() {
    let chronos2 = |m: &mut Model, horizon: u32| {
        let f = m.forecasts.get_mut("sales_fc").unwrap();
        f.methods = eightball_model::MethodSelection::List(vec![
            eightball_model::ForecastMethod::ChronosBolt,
        ]);
        f.chronos_model = Some(eightball_model::ChronosModel::Chronos2Small);
        f.regressors =
            vec![serde_json::from_value(serde_json::json!({ "series": "sales_history" })).unwrap()];
        f.horizon = horizon;
    };
    assert!(codes_after(|m| chronos2(m, 672)).is_empty());
    assert_eq!(codes_after(|m| chronos2(m, 673)), ["E012"]);
    let yaml = fixture().replace(
        "metric: rmse",
        "metric: rmse\n    chronos_model: chronos-2-small",
    );
    assert_eq!(
        io::from_yaml_str(&yaml).unwrap().forecasts["sales_fc"].chronos_model,
        Some(eightball_model::ChronosModel::Chronos2Small)
    );
}

#[test]
fn regression_arima_needs_regressors_and_runs_in_rolling_windows() {
    use eightball_model::{ForecastMethod, MethodSelection};
    let set = |m: &mut Model, regressors: bool, rolling: bool| {
        let f = m.forecasts.get_mut("sales_fc").unwrap();
        f.methods = MethodSelection::List(vec![ForecastMethod::RegressionArima]);
        f.regressors = if regressors {
            vec![serde_json::from_value(serde_json::json!({ "series": "sales_history" })).unwrap()]
        } else {
            vec![]
        };
        f.arima =
            serde_json::from_value(serde_json::json!({ "order": [1, 0, 0], "constant": true }))
                .unwrap();
        if rolling {
            f.validation =
                serde_json::from_value(serde_json::json!({ "kind": "rolling_windows", "size": 6 }))
                    .unwrap();
        }
    };
    assert_eq!(codes_after(|m| set(m, false, false)), ["E012"]);
    assert!(codes_after(|m| set(m, true, false)).is_empty());
    assert!(codes_after(|m| set(m, true, true)).is_empty());
    // Regressors in rolling windows are only for an explicit list with regression_arima.
    assert_eq!(
        codes_after(|m| {
            set(m, true, true);
            m.forecasts.get_mut("sales_fc").unwrap().methods = MethodSelection::default();
        }),
        ["E012"]
    );
    let mut m = io::from_yaml_str(&fixture()).unwrap();
    set(&mut m, true, false);
    let v = serde_json::to_value(&m).unwrap();
    assert!(json_schema_validator().is_valid(&v));
    assert_eq!(
        v["forecasts"]["sales_fc"]["methods"],
        serde_json::json!(["regression_arima"])
    );
}

fn json_schema_validator() -> jsonschema::Validator {
    jsonschema::validator_for(&json_schema()).expect("schema compiles")
}

#[test]
fn resample_parses_and_is_refused_where_unsupported() {
    let resample = |m: &mut Model, r: serde_json::Value| {
        m.data.get_mut("sales_history").unwrap().resample =
            Some(serde_json::from_value(r).unwrap());
    };
    let weekly = serde_json::json!({ "to": "weekly", "how": "sum", "week_end": "sat" });
    assert!(codes_after(|m| resample(m, weekly.clone())).is_empty());
    let monthly = serde_json::json!({ "to": "monthly", "how": "mean", "week_end": "sat" });
    assert_eq!(codes_after(|m| resample(m, monthly.clone())), ["E012"]);
    let vintages = |m: &mut Model| {
        resample(m, serde_json::json!({ "to": "quarterly", "how": "last" }));
        m.data.get_mut("sales_history").unwrap().fetch =
            Some(serde_json::json!({ "source": "fred", "series": "RSXFS" }));
        m.forecasts
            .get_mut("sales_fc")
            .unwrap()
            .validation
            .as_mut()
            .unwrap()
            .vintages = true;
    };
    assert_eq!(codes_after(vintages), ["E012"]);
    let hierarchy = |m: &mut Model| {
        resample(m, serde_json::json!({ "to": "yearly", "how": "max" }));
        let f = m.forecasts.get_mut("sales_fc").unwrap();
        f.methods = eightball_model::MethodSelection::default();
        f.hierarchy = Some(
            serde_json::from_value(serde_json::json!({ "node": "total", "keys": ["region"] }))
                .unwrap(),
        );
    };
    assert_eq!(codes_after(hierarchy), ["E012"]);
    let typo = io::from_yaml_str(
        "schema: 8ball/v0\nname: t\ndata:\n  s: { source: s.csv, resample: { to: monthly, how: average } }\n",
    );
    assert!(typo.is_err());
}

#[test]
fn prepare_steps_parse_round_trip_and_validate() {
    let yaml = r#"schema: 8ball/v0
name: t
data:
  sales:
    source: sales.csv
    prepare:
      - compute: { name: margin, expr: (price - cost) / price }
      - recode: { column: region, name: is_west, map: { West: 1 }, default: 0 }
      - recode: { column: units, map: { 10: ten } }
      - recode: { column: units, bins: [0, 5, 10], labels: [low, high] }
      - filter: { expr: units > 0 }
      - filter: { column: region, in: [West, North] }
      - filter: { column: year, equals: 2024 }
      - sort: { by: [region, units], descending: true }
      - aggregate: { by: [region], columns: { total: { column: units, how: sum } } }
      - pivot_wider: { id: region, names_from: month, values_from: total }
      - pivot_longer: { id: [region], names_to: month, values_to: total }
      - rename: { total: units }
      - select: [region, units]
      - drop_missing: {}
      - fill_missing: { column: units, method: previous }
      - fill_missing: { column: region, value: unknown }
"#;
    let m = io::from_yaml_str(yaml).unwrap();
    let steps = &m.data["sales"].prepare;
    assert_eq!(steps.len(), 16);
    let kinds: Vec<&str> = steps.iter().map(|s| s.kind()).collect();
    assert_eq!(kinds[..3], ["compute", "recode", "recode"]);
    assert!(errors(&m).is_empty(), "{:?}", errors(&m));
    let json = io::to_string(&m, Format::Json);
    assert_eq!(io::from_str(&json, Format::Json).unwrap(), m);
    let yaml = io::to_string(&m, Format::Yaml);
    assert_eq!(io::from_str(&yaml, Format::Yaml).unwrap(), m);
    let schema = jsonschema::validator_for(&json_schema()).unwrap();
    assert!(schema.is_valid(&serde_json::to_value(&m).unwrap()));

    let bad = |step: &str| {
        let m = io::from_yaml_str(&format!(
            "schema: 8ball/v0\nname: t\ndata:\n  s:\n    source: s.csv\n    prepare:\n      - select: [a]\n      - {step}\n"
        ))
        .unwrap();
        errors(&m)
    };
    assert_eq!(
        bad("filter: { column: a }"),
        [
            "error[E012] data.s.prepare[1]: filter: give `expr`, or `column` with one of `equals`, `in` or `not_in`"
        ]
    );
    assert_eq!(
        bad("filter: { expr: a > 1, column: a, equals: 1 }").len(),
        1
    );
    assert_eq!(
        bad("recode: { column: a, bins: [0, 1, 2], labels: [x] }"),
        [
            "error[E012] data.s.prepare[1].labels: recode: 3 edges need 2 labels (one per bin), got 1"
        ]
    );
    assert_eq!(
        bad("recode: { column: a, bins: [1, 0], labels: [x] }").len(),
        1
    );
    assert_eq!(bad("recode: { column: a }").len(), 1);
    assert_eq!(bad("fill_missing: { column: a }").len(), 1);
    assert_eq!(bad("select: [a, a]").len(), 1);
    assert_eq!(bad("sort: { by: [] }").len(), 1);
    assert_eq!(
        bad("pivot_longer: { id: a, names_to: v, values_to: v }").len(),
        1
    );
    let vintages = |m: &mut Model| {
        let d = m.data.get_mut("sales_history").unwrap();
        d.prepare =
            vec![serde_json::from_value(serde_json::json!({ "drop_missing": {} })).unwrap()];
        d.fetch = Some(serde_json::json!({ "source": "fred", "series": "RSXFS" }));
        let f = m.forecasts.get_mut("sales_fc").unwrap();
        f.validation.as_mut().unwrap().vintages = true;
    };
    assert_eq!(codes_after(vintages), ["E012"]);
    assert!(io::from_yaml_str("schema: 8ball/v0\nname: t\ndata:\n  s: { source: s.csv, prepare: [ { shuffle: {} } ] }\n").is_err());
    assert!(io::from_yaml_str("schema: 8ball/v0\nname: t\ndata:\n  s: { source: s.csv, prepare: [ { sort: { by: [a], order: up } } ] }\n").is_err());
}

#[test]
fn decision_tree_structure_and_probabilities_are_validated() {
    use eightball_model::{TreeBranch, TreeCriterion, TreeNode};
    fn tree(m: &mut Model) -> &mut eightball_model::DecisionTree {
        m.decision_tree.as_mut().unwrap()
    }
    fn chance(m: &mut Model) -> &mut Vec<TreeBranch> {
        match tree(m).nodes.get_mut("market").unwrap() {
            TreeNode::Chance { branches } => branches,
            _ => unreachable!(),
        }
    }
    assert_eq!(codes_after(|_| {}), Vec::<&str>::new());
    assert_eq!(codes_after(|m| tree(m).root = "nope".into()), ["E017"]);
    // Unknown child; `bust` is then unreachable.
    assert_eq!(
        codes_after(|m| chance(m)[1].child = "nope".into()),
        ["E017", "E017"]
    );
    // A cycle back to the root.
    assert_eq!(
        codes_after(|m| chance(m)[1].child = "go".into()),
        ["E017", "E017"]
    );
    assert_eq!(
        codes_after(|m| chance(m)[1].p = Param::Number(0.7)),
        ["E018"]
    );
    assert_eq!(
        codes_after(|m| chance(m)[1].p = Param::Number(0.75 + 1e-12)),
        Vec::<&str>::new(),
        "within 1e-9"
    );
    assert_eq!(
        codes_after(|m| chance(m)[0].p = Param::Number(-0.25)),
        ["E018"]
    );
    assert_eq!(
        codes_after(|m| chance(m).push(TreeBranch {
            p: Param::Number(0.0),
            child: "boom".into()
        })),
        Vec::<&str>::new()
    );
    assert_eq!(
        codes_after(|m| tree(m).criterion = TreeCriterion::Cvar { alpha: 0.0 }),
        ["E017"]
    );
    assert_eq!(
        codes_after(|m| tree(m).criterion = TreeCriterion::CertaintyEquivalent {
            risk_tolerance: -1.0
        }),
        ["E017"]
    );
    assert_eq!(
        codes_after(|m| {
            tree(m).nodes.insert(
                "orphan".into(),
                TreeNode::End {
                    payoff: Param::Number(1.0),
                },
            );
        }),
        ["E017"]
    );
}

#[test]
fn scenarios_apply_overrides_and_name_every_problem() {
    use eightball_model::{InputValue, Scenario, scenario};
    let base = io::from_yaml_str(&fixture()).unwrap();
    let m = scenario::apply(&base, "downturn").unwrap();
    assert!(m.scenarios.is_empty());
    assert_eq!(m.inputs["discount_rate"], InputValue::Number(0.1));
    // `params` changes only the named parameter; `dist` replaces a forecast-backed draw.
    assert_eq!(
        m.assumptions["units"].dist.as_ref().unwrap().describe(),
        "triangular(min 1000, mode 1200, max 2500)"
    );
    assert_eq!(
        m.assumptions["price"].dist.as_ref().unwrap().describe(),
        "triangular(min 9, mode 11, max 13)"
    );
    let sales = &m.assumptions["next_year_sales"];
    assert!(sales.from_forecast.is_none() && sales.dist.is_some());
    // Everything else, including the order of assumptions (their random streams), is the base's.
    assert_eq!(
        m.assumptions.keys().collect::<Vec<_>>(),
        base.assumptions.keys().collect::<Vec<_>>()
    );
    assert_eq!(m.assumptions["unit_cost"], base.assumptions["unit_cost"]);
    assert_eq!(m.formulas, base.formulas);
    assert_eq!(
        scenario::describe(&base, &base.scenarios["downturn"]),
        [
            "input discount_rate: 0.08 → 0.1",
            "assumption units (triangular): mode 1500 → 1200",
            "assumption price: normal(mean INDEX(base_prices, 2), sd 1.5) → triangular(min 9, mode 11, max 13)",
            "assumption next_year_sales: forecast sales_fc → normal(mean 100, sd 10)",
        ]
    );
    let unknown = scenario::apply(&base, "boom").unwrap_err();
    assert_eq!(unknown[0].code, "E026");
    assert!(
        unknown[0].message.contains("scenarios: downturn"),
        "{}",
        unknown[0].message
    );

    let with = |name: &str, s: serde_json::Value| {
        let mut m = base.clone();
        let s: Scenario = serde_json::from_value(s).unwrap();
        m.scenarios.insert(name.into(), s);
        validate(&m)
            .into_iter()
            .filter(|d| d.path.starts_with("scenarios"))
            .map(|d| format!("{} {}: {}", d.code, d.path, d.message))
            .collect::<Vec<_>>()
    };
    let ok = serde_json::json!({ "inputs": { "region": "APAC" } });
    assert_eq!(
        with("Base", ok.clone()),
        [
            "E026 scenarios.Base: 'Base' names the base model in comparisons; choose another scenario name"
        ]
    );
    assert_eq!(
        with(" ", ok)[0].split(':').next().unwrap(),
        "E026 scenarios. "
    );
    assert_eq!(
        with(
            "x",
            serde_json::json!({ "inputs": { "units": 1, "nope": 2 }, "assumptions": { "discount_rate": { "params": { "mean": 1 } } } })
        ),
        [
            "E026 scenarios.x.inputs.units: 'units' is not an input of the model (it is an assumption)",
            "E026 scenarios.x.inputs.nope: 'nope' is not an input of the model",
            "E026 scenarios.x.assumptions.discount_rate: 'discount_rate' is not an assumption of the model (it is an input)",
        ]
    );
    assert_eq!(
        with(
            "x",
            serde_json::json!({ "assumptions": {
            "units": {},
            "share": { "params": { "sd": 1 } },
            "churn": { "params": { "lower": 0 } },
            "next_year_sales": { "params": { "mean": 1 } },
        } })
        ),
        [
            "E027 scenarios.x.assumptions.units: give a replacement `dist` or `params` to change",
            "E027 scenarios.x.assumptions.share.params.sd: 'sd' is not a parameter of beta pert (parameters: min, mode, max)",
            "E027 scenarios.x.assumptions.churn.params.lower: metalog has no parameters to set by name; give a replacement `dist`",
            "E027 scenarios.x.assumptions.next_year_sales.params.mean: a forecast-backed assumption has no parameters to set by name; give a replacement `dist`",
        ]
    );
    // `params` on top of a replacement `dist` name the new distribution's parameters.
    assert_eq!(
        with(
            "x",
            serde_json::json!({ "assumptions": { "share": { "dist": { "type": "normal", "mean": 0.1, "sd": 0.01 }, "params": { "sd": 0.02 } } } })
        ),
        Vec::<String>::new()
    );
    // Errors of the scenario's model that the base model does not have, at the scenario's path.
    assert_eq!(
        with(
            "x",
            serde_json::json!({ "assumptions": { "units": { "params": { "min": 2000 } } } })
        ),
        [
            "E005 scenarios.x.assumptions.units.dist.mode: triangular: min must be <= mode (got 2000 and 1500)"
        ]
    );
}
