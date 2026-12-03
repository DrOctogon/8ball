use eightball_data::{
    Cell, Frequency, excel_serial_to_iso, future_labels, load, panel, parse_date, parse_number,
    series,
};

fn tmp(name: &str, body: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("8ball-data-{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    let p = d.join(name);
    std::fs::write(&p, body).unwrap();
    p
}

#[test]
fn csv_with_dates_numbers_and_gaps() {
    let p = tmp(
        "sales.csv",
        "\u{feff}month,units,note\n2024-01-01,\"1,200\",a\n2024-02-01,1300,\n2024-03-01,,b\n2024-04-01,$1450,c\n",
    );
    let t = load(&p, None).unwrap();
    assert_eq!(t.rows(), 4);
    let s = series(&t, None, None).unwrap();
    assert_eq!(s.name, "units");
    assert_eq!(
        s.values,
        vec![Some(1200.0), Some(1300.0), None, Some(1450.0)]
    );
    assert_eq!(s.frequency, Frequency::Monthly);
    assert_eq!(
        future_labels(&s.labels, s.frequency, 2),
        ["2024-05-01", "2024-06-01"]
    );
}

#[test]
fn semicolon_and_tsv_and_json() {
    let p = tmp("eu.csv", "t;v\n1;2,5\n2;3\n");
    let t = load(&p, None).unwrap();
    assert_eq!(t.columns.len(), 2);
    let p = tmp("x.tsv", "a\tb\n1\t2\n3\t4\n");
    assert_eq!(
        load(&p, None).unwrap().column("b").unwrap().numbers(),
        vec![Some(2.0), Some(4.0)]
    );
    let p = tmp(
        "x.json",
        r#"[{"week":"2025-01-06","y":5},{"week":"2025-01-13","y":7,"extra":true},{"week":"2025-01-20","y":6}]"#,
    );
    let t = load(&p, None).unwrap();
    let s = series(&t, Some("week"), Some("y")).unwrap();
    assert_eq!(s.frequency, Frequency::Weekly);
    assert_eq!(
        t.column("extra").unwrap().cells,
        vec![Cell::Empty, Cell::Number(1.0), Cell::Empty]
    );
    assert!(load(&tmp("x.foo", ""), None).is_err());
    assert!(series(&t, Some("nope"), None).is_err());
}

#[test]
fn number_and_date_parsing() {
    assert_eq!(parse_number("1,234.5"), Some(1234.5));
    assert_eq!(parse_number("45%"), Some(0.45));
    assert_eq!(parse_number("(3)"), Some(-3.0));
    assert_eq!(parse_number("abc"), None);
    assert_eq!(parse_date("1970-01-01"), Some(0));
    assert_eq!(parse_date("2024-03-01"), Some(19783));
    assert_eq!(excel_serial_to_iso(45_383.0), "2024-04-01");
    assert_eq!(parse_date("2024-13-01"), None);
    // Month-end handling and numeric labels.
    assert_eq!(
        future_labels(
            &[
                "2024-01-31".into(),
                "2024-02-29".into(),
                "2024-03-31".into()
            ],
            Frequency::Monthly,
            1
        ),
        ["2024-04-30"]
    );
    assert_eq!(
        future_labels(&["2019".into(), "2020".into()], Frequency::Periods, 2),
        ["2021", "2022"]
    );
}

#[test]
fn reads_parquet_with_dates_nulls_and_timestamps() {
    for f in ["sales_snappy.parquet", "sales_zstd.parquet"] {
        let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures")
            .join(f);
        let t = eightball_data::load(&p, None).unwrap();
        let names: Vec<&str> = t.columns.iter().map(|c| c.name.as_str()).collect();
        assert_eq!(names, ["month", "sales", "units", "region", "stamp"], "{f}");
        assert_eq!(t.rows(), 6);
        let s = eightball_data::series(&t, Some("month"), Some("sales")).unwrap();
        assert_eq!(s.labels[0], "2024-01-01");
        assert_eq!(s.values[2], None);
        assert_eq!(s.values[3], Some(130.25));
        assert_eq!(s.frequency, eightball_data::Frequency::Monthly);
        let stamp = t.column("stamp").unwrap();
        assert_eq!(stamp.cells[0].text(), "2024-01-01");
        assert_eq!(stamp.cells[5].text(), "2024-06-01T12:30:00");
        assert_eq!(t.column("units").unwrap().numbers()[1], Some(11.0));
    }
}

#[test]
fn reads_sqlite_tables_and_read_only_queries() {
    let dir = std::env::temp_dir().join(format!("8ball-sqlite-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let p = dir.join("shop.sqlite");
    let _ = std::fs::remove_file(&p);
    {
        let c = rusqlite::Connection::open(&p).unwrap();
        c.execute_batch(
            "CREATE TABLE orders (day TEXT, amount REAL, qty INTEGER, note TEXT);
             INSERT INTO orders VALUES ('2024-01-01', 10.5, 1, 'a'), ('2024-01-02', NULL, 2, NULL), ('2024-01-03', 12.0, 3, 'c');
             CREATE TABLE other (x INTEGER); INSERT INTO other VALUES (7);",
        )
        .unwrap();
    }
    let t = eightball_data::load(&p, None).unwrap();
    assert_eq!(t.columns.len(), 4);
    let s = eightball_data::series(&t, None, Some("amount")).unwrap();
    assert_eq!(s.values, [Some(10.5), None, Some(12.0)]);
    assert_eq!(s.frequency, eightball_data::Frequency::Daily);
    assert_eq!(
        eightball_data::load(&p, Some("other"))
            .unwrap()
            .column("x")
            .unwrap()
            .numbers(),
        [Some(7.0)]
    );
    let q = eightball_data::load(
        &p,
        Some("SELECT day, qty * 2 AS twice FROM orders WHERE qty > 1"),
    )
    .unwrap();
    assert_eq!(q.column("twice").unwrap().numbers(), [Some(4.0), Some(6.0)]);
    assert!(eightball_data::load(&p, Some("WITH x AS (SELECT 1) DELETE FROM orders")).is_err());
    assert!(eightball_data::load(&p, Some("missing_table")).is_err());
}

#[test]
fn long_format_splits_into_series_sorted_by_date() {
    // Numeric store ids must not be taken as the value column; rows arrive out of order.
    let p = tmp(
        "panel.csv",
        "store,month,sales\n7,2024-02-01,12\n3,2024-01-01,30\n7,2024-01-01,10\n3,2024-02-01,31\n7,2024-03-01,14\n",
    );
    let t = load(&p, None).unwrap();
    let ps = panel(&t, "store", None, None).unwrap();
    let got: Vec<(&str, Vec<Option<f64>>)> = ps
        .iter()
        .map(|s| (s.name.as_str(), s.values.clone()))
        .collect();
    assert_eq!(
        got,
        [
            ("7", vec![Some(10.0), Some(12.0), Some(14.0)]),
            ("3", vec![Some(30.0), Some(31.0)])
        ]
    );
    assert_eq!(ps[0].labels, ["2024-01-01", "2024-02-01", "2024-03-01"]);
    assert_eq!(ps[0].time.as_deref(), Some("month"));
    assert_eq!(ps[0].frequency, Frequency::Monthly);
}

#[test]
fn long_format_rejects_duplicate_periods_and_missing_ids() {
    let dup = tmp("dup.csv", "id,day,v\na,2024-01-01,1\na,2024-01-01,2\n");
    let e = panel(&load(&dup, None).unwrap(), "id", None, None).unwrap_err();
    assert!(
        e.to_string().contains("more than one row for 2024-01-01"),
        "{e}"
    );
    let blank = tmp("blank.csv", "id,v\na,1\n,2\n");
    let e = panel(&load(&blank, None).unwrap(), "id", None, None).unwrap_err();
    assert!(e.to_string().contains("row 2 has no value"), "{e}");
    // Without a time column each series is numbered from 1.
    let plain = tmp("plain.csv", "id,v\na,1\nb,5\na,2\n");
    let ps = panel(&load(&plain, None).unwrap(), "id", None, None).unwrap();
    assert_eq!(ps[0].labels, ["1", "2"]);
    assert_eq!(ps[1].values, [Some(5.0)]);
}

#[test]
fn encrypted_files_load_like_plaintext() {
    let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/sales_snappy.parquet");
    let plain = [
        tmp("enc.csv", "month,units\n2024-01-01,10\n2024-02-01,12\n"),
        tmp("enc.json", r#"[{"a": 1, "b": "x"}, {"a": 2}]"#),
        fixture,
    ];
    eightball_crypt::with_passphrase(Some("data pass"), || {
        for p in &plain {
            let enc = std::env::temp_dir()
                .join(format!("8ball-data-{}", std::process::id()))
                .join(format!("{}.age", p.file_name().unwrap().to_string_lossy()));
            let bytes = eightball_crypt::encrypt(&std::fs::read(p).unwrap(), "data pass").unwrap();
            std::fs::write(&enc, bytes).unwrap();
            let json = |t| serde_json::to_value(t).unwrap();
            assert_eq!(
                json(&load(&enc, None).unwrap()),
                json(&load(p, None).unwrap()),
                "{}",
                enc.display()
            );
            let sqlite = enc.with_file_name("shop.sqlite.age");
            std::fs::write(&sqlite, b"x").unwrap();
            assert!(
                load(&sqlite, None)
                    .unwrap_err()
                    .to_string()
                    .contains("decrypt it")
            );
        }
    });
    let wrong = eightball_crypt::with_passphrase(Some("nope"), || {
        load(&plain[0].with_extension("csv.age"), None).unwrap_err()
    });
    assert!(wrong.to_string().contains("wrong passphrase"), "{wrong}");
}
