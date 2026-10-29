use eightball_data::{Cell, Column, Frequency, Table, future_labels, load, panel};

fn table(labels: &[&str]) -> Table {
    Table {
        columns: vec![
            Column {
                name: "id".into(),
                cells: labels.iter().map(|_| Cell::Text("a".into())).collect(),
            },
            Column {
                name: "time".into(),
                cells: labels.iter().map(|s| Cell::Text((*s).into())).collect(),
            },
            Column {
                name: "v".into(),
                cells: (0..labels.len()).map(|n| Cell::Number(n as f64)).collect(),
            },
        ],
    }
}

#[test]
fn panel_rejects_gaps_and_duplicates_before_forecasting() {
    for labels in [
        vec!["2024-01-01", "2024-01-02", "2024-01-04", "2024-01-05"],
        vec!["1", "2", "2", "3"],
        vec!["1", "2.0", "2", "3"],
        vec!["1", "2", "4", "5"],
        vec!["2024-01-01", "bad", "2024-01-01"],
        vec!["2024-01-01", "bad", "2024-01-03"],
        vec!["2024-01-01", "2024-02-30", "2024-03-01"],
        vec!["1", "NaN", "3"],
        vec!["2024-01-01", "", "2024-01-03"],
    ] {
        assert!(
            panel(&table(&labels), "id", Some("time"), Some("v")).is_err(),
            "{labels:?}"
        );
    }
}

#[test]
fn numeric_timestamps_are_sorted_and_extrapolated_by_their_actual_step() {
    let data = table(&["1704067320", "1704067200", "1704067260"]);
    let p = panel(&data, "id", Some("time"), Some("v")).unwrap();
    assert_eq!(p[0].labels, ["1704067200", "1704067260", "1704067320"]);
    assert_eq!(p[0].values, [Some(1.0), Some(2.0), Some(0.0)]);
    assert_eq!(
        future_labels(&p[0].labels, p[0].frequency, 2),
        ["1704067380", "1704067440"]
    );
    let epoch = table(&[
        "1704067200.0",
        "1704067200.1",
        "1704067200.2",
        "1704067200.3",
    ]);
    let p = panel(&epoch, "id", Some("time"), Some("v")).unwrap();
    for (label, expected) in future_labels(&p[0].labels, p[0].frequency, 2)
        .iter()
        .zip([1704067200.4, 1704067200.5])
    {
        assert!((label.parse::<f64>().unwrap() - expected).abs() < 1e-6);
    }
    let frac: Vec<String> = ["1.25", "1.5", "1.75"]
        .iter()
        .map(|s| (*s).into())
        .collect();
    assert_eq!(future_labels(&frac, Frequency::Periods, 2), ["2", "2.25"]);
}

#[test]
fn calendar_month_lengths_do_not_look_like_missing_periods() {
    for dates in [
        vec!["2024-01-31", "2024-02-29", "2024-03-31", "2024-04-30"],
        vec!["2024-01-01", "2024-02-01", "2024-03-01", "2024-04-01"],
    ] {
        assert!(panel(&table(&dates), "id", Some("time"), Some("v")).is_ok());
    }
}

#[test]
fn exact_large_ids_survive_json_sqlite_and_parquet_loading() {
    let dir = std::env::temp_dir().join(format!("8ball-exact-ids-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("ids.json");
    std::fs::write(
        &path,
        r#"[{"id":9007199254740992,"v":1},{"id":9007199254740993,"v":2}]"#,
    )
    .unwrap();
    let p = panel(&load(&path, None).unwrap(), "id", None, Some("v")).unwrap();
    assert_eq!(
        p.iter().map(|s| s.name.as_str()).collect::<Vec<_>>(),
        ["9007199254740992", "9007199254740993"]
    );
    let path = dir.join("ids.sqlite");
    let db = rusqlite::Connection::open(&path).unwrap();
    db.execute_batch("DROP TABLE IF EXISTS ids; CREATE TABLE ids(id INTEGER, v REAL); INSERT INTO ids VALUES (9007199254740992, 1), (9007199254740993, 2);").unwrap();
    drop(db);
    let p = panel(&load(&path, Some("ids")).unwrap(), "id", None, Some("v")).unwrap();
    assert_eq!(
        p.iter().map(|s| s.name.as_str()).collect::<Vec<_>>(),
        ["9007199254740992", "9007199254740993"]
    );
    let path = dir.join("ids.parquet");
    use parquet::{
        data_type::{DoubleType, Int64Type},
        file::writer::SerializedFileWriter,
        schema::parser::parse_message_type,
    };
    let schema = std::sync::Arc::new(
        parse_message_type("message ids { REQUIRED INT64 id; REQUIRED DOUBLE v; }").unwrap(),
    );
    let mut writer = SerializedFileWriter::new(
        std::fs::File::create(&path).unwrap(),
        schema,
        Default::default(),
    )
    .unwrap();
    let mut group = writer.next_row_group().unwrap();
    let mut id = group.next_column().unwrap().unwrap();
    id.typed::<Int64Type>()
        .write_batch(&[9007199254740992_i64, 9007199254740993_i64], None, None)
        .unwrap();
    id.close().unwrap();
    let mut v = group.next_column().unwrap().unwrap();
    v.typed::<DoubleType>()
        .write_batch(&[1.0, 2.0], None, None)
        .unwrap();
    v.close().unwrap();
    group.close().unwrap();
    writer.close().unwrap();
    let p = panel(&load(&path, None).unwrap(), "id", None, Some("v")).unwrap();
    assert_eq!(
        p.iter().map(|s| s.name.as_str()).collect::<Vec<_>>(),
        ["9007199254740992", "9007199254740993"]
    );
    std::fs::remove_dir_all(dir).unwrap();
}
