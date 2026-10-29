use eightball_forecast::{Method, Options, Validation, arima, forecast};

#[test]
fn failed_arima_fit_never_becomes_a_naive_winner() {
    let values: Vec<_> = (1..=20).map(|x| Some(x as f64)).collect();
    for validation in [
        Validation::InSample,
        Validation::Holdout(5),
        Validation::RollingWindows {
            backtest_length: 5,
            stride: 1,
        },
    ] {
        let mut opts = Options {
            methods: Some(vec![Method::Arima]),
            arima: Some(arima::Order {
                p: 100,
                ..Default::default()
            }),
            validation,
            paths: 0,
            ..Options::default()
        };
        assert!(forecast(&values, &opts).is_err(), "{validation:?}");
        opts.methods = Some(vec![Method::Arima, Method::SingleExponentialSmoothing]);
        let f = forecast(&values, &opts).unwrap();
        assert_eq!(f.best.method, Method::SingleExponentialSmoothing);
        assert!(f.ranking.iter().all(|m| m.method != Method::Arima));
    }
}
