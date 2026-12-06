use eightball_model::io;
use eightball_sim::{RunOptions, run};
use eightball_store::{ChangeKind, History, explain, model_diff, result_diff};

const V1: &str = "# cash model\nschema: 8ball/v0\nname: cash\ninputs: { price: 10 }\nassumptions:\n  units: { dist: { type: normal, mean: 1000, sd: 100 } }\n  cost: { dist: { type: normal, mean: 6000, sd: 500 } }\nformulas:\n  profit: price * units - cost\noutputs: { profit: {} }\n";
const V2: &str = "# cash model\nschema: 8ball/v0\nname: cash v2\ninputs: { price: 12 }\nassumptions:\n  units: { dist: { type: normal, mean: 1000, sd: 300 } }\n  cost: { dist: { type: normal, mean: 6000, sd: 500 } }\nformulas:\n  profit: price * units - cost - fee\n  fee: 500\noutputs: { profit: {} }\n";

fn tmpdir(name: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("8ball-store-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

#[test]
fn snapshots_runs_branches_and_log() {
    let dir = tmpdir("hist");
    let h = History::for_model(&dir.join("cash.8ball.yaml"));
    assert!(h.log(None).unwrap().is_empty());
    let a = h.snapshot(V1, "first").unwrap();
    // Identical text does not create a new snapshot.
    assert_eq!(h.snapshot(V1, "again").unwrap().id, a.id);
    let m = io::from_yaml_str(V1).unwrap();
    let r = run(
        &m,
        &RunOptions {
            trials: Some(2000),
            seed: Some(1),
            ..Default::default()
        },
    )
    .unwrap();
    let ran = h.record_run(V1, &r, "baseline run").unwrap();
    assert_eq!(ran.parent.as_deref(), Some(a.id.as_str()));
    assert!((ran.run.as_ref().unwrap().outputs["profit"].mean - 4000.0).abs() < 100.0);
    // Exact text (with comments) is kept.
    assert_eq!(h.text(&a).unwrap(), V1);

    h.create_branch("pricing", None).unwrap();
    assert_eq!(h.current_branch(), "pricing");
    let b = h.snapshot(V2, "raise price").unwrap();
    assert_eq!(
        h.log(None)
            .unwrap()
            .iter()
            .map(|e| e.id.as_str())
            .collect::<Vec<_>>(),
        [b.id.as_str(), ran.id.as_str(), a.id.as_str()]
    );
    h.switch("main").unwrap();
    assert_eq!(h.log(None).unwrap().len(), 2);
    assert_eq!(h.entry("pricing").unwrap().id, b.id);
    assert_eq!(h.entry(&b.id[..6]).unwrap().id, b.id, "prefix lookup");
    assert!(h.create_branch("pricing", None).is_err());
    assert!(h.entry("nope").is_err());
    assert!(dir.join(".8ball/cash.8ball.yaml/log.jsonl").exists());
}

#[test]
fn model_diff_is_per_node_with_leaf_detail() {
    let (a, b) = (
        io::from_yaml_str(V1).unwrap(),
        io::from_yaml_str(V2).unwrap(),
    );
    let d = model_diff(&a, &b);
    let find = |p: &str| {
        d.iter()
            .find(|c| c.path == p)
            .unwrap_or_else(|| panic!("{p} in {d:?}"))
    };
    assert_eq!(find("inputs.price").detail, "10 → 12");
    assert_eq!(find("assumptions.units").detail, "dist.sd: 100 → 300");
    assert_eq!(find("formulas.fee").kind, ChangeKind::Added);
    assert_eq!(find("formulas.profit").kind, ChangeKind::Changed);
    assert_eq!(find("name").detail, "cash → cash v2");
    assert!(d.iter().all(|c| c.path != "assumptions.cost"));
}

#[test]
fn explain_attributes_the_mean_shift_to_each_change() {
    let (a, b) = (
        io::from_yaml_str(V1).unwrap(),
        io::from_yaml_str(V2).unwrap(),
    );
    let e = explain(&a, &b, 20_000, 7, None).unwrap();
    let o = &e.outputs[0];
    // Mean profit: 10·1000 − 6000 = 4000 → 12·1000 − 6000 − 500 = 5500.
    assert!(
        (o.total.delta_mean.unwrap() - 1500.0).abs() < 60.0,
        "{:?}",
        o.total
    );
    let c = |p: &str| o.contributions.iter().find(|c| c.change == p).unwrap();
    // Price alone: +2·1000 = +2000. The sd change moves the spread, not the mean.
    assert!((c("inputs.price").delta_mean.unwrap() - 2000.0).abs() < 60.0);
    assert!(c("assumptions.units").delta_mean.unwrap().abs() < 60.0);
    assert!(
        c("assumptions.units").delta_p95.unwrap() > 300.0,
        "wider units distribution raises P95"
    );
    // `profit` now references `fee`, which does not exist in the old model on its own.
    assert!(c("formulas.profit").note.as_ref().unwrap().contains("E021"));
    assert_eq!(c("name").delta_mean, Some(0.0));
    // profit + fee together = −500 shows up as interaction (dependent changes).
    assert!(
        (o.interaction_mean.unwrap() + 500.0).abs() < 60.0,
        "{:?}",
        o.interaction_mean
    );
    let rd = result_diff(
        &eightball_store::RunRecord::from_result(
            &run(
                &a,
                &RunOptions {
                    trials: Some(5000),
                    seed: Some(1),
                    ..Default::default()
                },
            )
            .unwrap(),
        ),
        &eightball_store::RunRecord::from_result(
            &run(
                &b,
                &RunOptions {
                    trials: Some(5000),
                    seed: Some(1),
                    ..Default::default()
                },
            )
            .unwrap(),
        ),
    );
    assert!(rd[0].delta_mean.unwrap() > 1000.0);
}

#[test]
fn encrypted_models_have_no_plaintext_history() {
    let dir = tmpdir("encrypted");
    let h = History::for_model(&dir.join("cash.8ball.yaml.age"));
    assert!(matches!(
        h.snapshot(V1, "first"),
        Err(eightball_store::StoreError::Encrypted)
    ));
    assert!(!dir.join(".8ball").exists());
}

fn fixture(name: &str) -> eightball_model::Model {
    io::load(
        &std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures")
            .join(name),
    )
    .unwrap()
}

#[test]
fn diff_lists_every_semantic_change_in_sentences() {
    let (old, new) = (
        fixture("diff-old.8ball.yaml"),
        fixture("diff-new.8ball.yaml"),
    );
    let d = model_diff(&old, &new);
    let lines: Vec<String> = d
        .iter()
        .map(|c| {
            let sym = match c.kind {
                ChangeKind::Added => "+",
                ChangeKind::Removed => "-",
                ChangeKind::Changed => "~",
            };
            format!("{sym} {}", c.summary)
        })
        .collect();
    assert_eq!(
        lines,
        [
            "~ Model name: Shop plan → Shop plan v2",
            "~ Setting trials: 1000 → 5000",
            "+ New setting seed: 42",
            "~ Input price: 10 → 12",
            "- Removed input fee (was 20)",
            "~ Input rents: 1: 110 → 120; 2: (added) 130",
            "+ New input vacancy = 0.05",
            "~ Assumption units (normal): sd 100 → 150",
            "~ Assumption cost: triangular(min 4, mode 5, max 7) → uniform(min 4, max 7)",
            "~ Assumption churn: truncate: (added) {\"max\":0.12}",
            "- Removed assumption legacy (was uniform(min 0, max 1))",
            "+ New assumption tax_rate: uniform(min 0.18, max 0.22)",
            "~ Correlations: pairs.0.2: -0.3 → -0.5",
            "~ Formula revenue: price * units → price * units * (1 - vacancy)",
            "~ Formula profit: revenue - cost * units - fee → (revenue - cost * units) * (1 - tax_rate)",
            "~ Output profit: certainty.min: 0 → 100",
            "+ New output revenue: {}",
            "~ Data entry sales: fetch.series: RSXFS → RSAFS; prepare.1.sort.descending: (added) true; prepare.2: (added) {\"drop_missing\":{}}",
            "~ Scenario downturn: assumptions: (added) {\"units\":{\"params\":{\"mean\":800}}}",
            "- Removed scenario cheap_rent (was 1 override)",
            "+ New scenario boom (1 override)",
        ]
    );
    let c = d.iter().find(|c| c.path == "assumptions.units").unwrap();
    assert_eq!(
        (c.section.as_str(), c.name.as_deref()),
        ("assumptions", Some("units"))
    );
    assert_eq!(c.detail, "dist.sd: 100 → 150");
    let t = d.iter().find(|c| c.path == "name").unwrap();
    assert_eq!((t.section.as_str(), t.name.as_deref()), ("name", None));
    // Formatting, comments and key order are not changes.
    let again = io::from_yaml_str(&io::to_yaml_string(&new)).unwrap();
    assert_eq!(model_diff(&new, &again), []);
}
