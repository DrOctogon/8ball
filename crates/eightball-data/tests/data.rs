use eightball_data::{
    Cell, Frequency, excel_serial_to_iso, future_labels, load, parse_date, parse_number, series,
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
