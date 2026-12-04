//! SDMX-CSV parsing on recorded ECB, Eurostat, IMF and BIS responses.

use eightball_connectors::{Request, SdmxAgency, fetch, parse_sdmx_csv};

fn fixture(name: &str) -> String {
    std::fs::read_to_string(format!(
        "{}/tests/fixtures/{name}",
        env!("CARGO_MANIFEST_DIR")
    ))
    .unwrap()
}

#[test]
fn ecb_monthly_exchange_rate() {
    let f = parse_sdmx_csv(
        SdmxAgency::Ecb,
        "EXR",
        "M.USD.EUR.SP00.A",
        &fixture("sdmx-ecb.csv"),
    )
    .unwrap();
    assert_eq!(f.labels, ["2024-01-01", "2024-02-01", "2024-03-01"]);
    assert_eq!(
        f.values,
        [Some(1.0905136363636), Some(1.0794714285714), Some(1.08722)]
    );
    assert_eq!(f.name, "M.USD.EUR.SP00.A");
    assert_eq!(
        f.description,
        "ECB EXR M.USD.EUR.SP00.A — US dollar/Euro ECB reference exchange rate"
    );
}

#[test]
fn eurostat_imf_and_bis() {
    let eu = parse_sdmx_csv(
        SdmxAgency::Eurostat,
        "prc_hicp_manr",
        "M.RCH_A.CP00.EA20",
        &fixture("sdmx-eurostat.csv"),
    )
    .unwrap();
    assert_eq!(eu.labels, ["2024-01-01", "2024-02-01", "2024-03-01"]);
    assert_eq!(eu.values, [Some(2.8), Some(2.6), Some(2.4)]);
    // IMF: 2024-M01 periods and long quoted fields with commas and newlines.
    let imf = parse_sdmx_csv(
        SdmxAgency::Imf,
        "IMF.STA,CPI",
        "USA.CPI._T.IX.M",
        &fixture("sdmx-imf.csv"),
    )
    .unwrap();
    assert_eq!(imf.labels, ["2024-01-01", "2024-02-01", "2024-03-01"]);
    assert_eq!(imf.values[0], Some(141.439679347689));
    let bis = parse_sdmx_csv(
        SdmxAgency::Bis,
        "WS_CBPOL",
        "M.US",
        &fixture("sdmx-bis.csv"),
    )
    .unwrap();
    assert_eq!(bis.values, [Some(5.375); 3]);
    assert!(bis.description.contains("Central bank policy rates"));
}

#[test]
fn several_series_are_refused_with_their_keys() {
    let e = parse_sdmx_csv(
        SdmxAgency::Ecb,
        "EXR",
        "M.USD+GBP.EUR.SP00.A",
        &fixture("sdmx-ecb-multi.csv"),
    )
    .unwrap_err()
    .to_string();
    assert!(e.contains("matches 2 series"), "{e}");
    assert!(
        e.contains("CURRENCY=GBP") && e.contains("CURRENCY=USD"),
        "{e}"
    );
    // BIS puts free-text attributes before TIME_PERIOD; they are not listed.
    let bis = "FREQ,REF_AREA,TITLE,TIME_PERIOD,OBS_VALUE\nM,US,Policy rate - United States,2024-01,5\nM,GB,Policy rate - United Kingdom,2024-01,5\n";
    let e = parse_sdmx_csv(SdmxAgency::Bis, "WS_CBPOL", "M.US+GB", bis)
        .unwrap_err()
        .to_string();
    assert!(e.contains("(REF_AREA=US; REF_AREA=GB)"), "{e}");
}

#[test]
fn blank_values_quarters_and_bad_responses() {
    let body = "DATAFLOW,FREQ,REF_AREA,TIME_PERIOD,OBS_VALUE\nX,Q,US,2024-Q2,\"1,5\"\nX,Q,US,2024-Q1,\nX,Q,US,2024-Q3,2.5\n";
    let f = parse_sdmx_csv(SdmxAgency::Bis, "X", "Q.US", body).unwrap();
    assert_eq!(f.labels, ["2024-01-01", "2024-04-01", "2024-07-01"]);
    assert_eq!(f.values, [None, None, Some(2.5)]);
    assert!(
        parse_sdmx_csv(SdmxAgency::Ecb, "X", "Y", "<html>no</html>")
            .unwrap_err()
            .to_string()
            .contains("SDMX-CSV")
    );
    assert!(
        parse_sdmx_csv(SdmxAgency::Ecb, "X", "Y", "TIME_PERIOD,OBS_VALUE\n")
            .unwrap_err()
            .to_string()
            .contains("no observations")
    );
    assert!(
        parse_sdmx_csv(
            SdmxAgency::Ecb,
            "X",
            "Y",
            "TIME_PERIOD,OBS_VALUE\n2024-D001,1\n"
        )
        .unwrap_err()
        .to_string()
        .contains("2024-D001")
    );
}

#[test]
fn request_json_and_oecd_is_explained() {
    let req: Request = serde_json::from_str(
        r#"{"source":"sdmx","agency":"imf","flow":"IMF.STA,CPI","key":"USA.CPI._T.IX.M","start":"2020"}"#,
    )
    .unwrap();
    assert_eq!(
        req,
        Request::Sdmx {
            agency: SdmxAgency::Imf,
            flow: "IMF.STA,CPI".into(),
            key: "USA.CPI._T.IX.M".into(),
            start: Some("2020".into()),
            end: None,
        }
    );
    assert_eq!(
        serde_json::to_value(&req).unwrap()["agency"],
        serde_json::json!("imf")
    );
    let e = serde_json::from_str::<Request>(
        r#"{"source":"sdmx","agency":"oecd","flow":"X","key":"Y"}"#,
    )
    .unwrap_err()
    .to_string();
    assert!(e.contains("Cloudflare"), "{e}");
}

#[test]
#[ignore = "live: ECB, Eurostat, IMF and BIS"]
fn live_sdmx() {
    for (agency, flow, key) in [
        (SdmxAgency::Ecb, "EXR", "M.USD.EUR.SP00.A"),
        (SdmxAgency::Eurostat, "prc_hicp_manr", "M.RCH_A.CP00.EA20"),
        (SdmxAgency::Imf, "IMF.STA,CPI", "USA.CPI._T.IX.M"),
        (SdmxAgency::Bis, "WS_CBPOL", "M.US"),
    ] {
        let f = fetch(&Request::Sdmx {
            agency,
            flow: flow.into(),
            key: key.into(),
            start: Some("2023-01".into()),
            end: Some("2023-12".into()),
        })
        .unwrap_or_else(|e| panic!("{agency}: {e}"));
        assert_eq!(f.labels.len(), 12, "{agency}");
        assert_eq!(f.labels[0], "2023-01-01", "{agency}");
    }
}
