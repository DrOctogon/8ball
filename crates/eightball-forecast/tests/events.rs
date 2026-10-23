use eightball_forecast::events::{Event, Repeat};
use eightball_forecast::{Options, forecast};

/// Seasonal series with a two-month promotion every six months (+80, then +40).
fn promo_series() -> (Vec<Option<f64>>, Event) {
    let ev = Event {
        name: "promotion".into(),
        start: 3,
        duration: 2,
        repeat: Repeat::Every { interval: 6 },
    };
    let y = (0..96)
        .map(|t| {
            let base = 500.0
                + 2.0 * t as f64
                + 40.0 * (2.0 * std::f64::consts::PI * t as f64 / 12.0).sin();
            let noise = ((t * 7919) % 13) as f64 - 6.0;
            let promo = if t >= 3 && (t - 3) % 6 == 0 {
                80.0
            } else if t >= 4 && (t - 4) % 6 == 0 {
                40.0
            } else {
                0.0
            };
            Some(base + noise + promo)
        })
        .collect();
    (y, ev)
}

#[test]
fn event_effects_are_estimated_and_reapplied() {
    let (y, ev) = promo_series();
    let opts = Options {
        horizon: 12,
        period_hint: Some(12),
        events: vec![ev.clone()],
        ..Options::default()
    };
    let f = forecast(&y, &opts).unwrap();
    let e = &f.events[0];
    assert_eq!(e.historical_occurrences, 16);
    assert!((e.effect[0] - 80.0).abs() < 15.0, "{:?}", e.effect);
    assert!((e.effect[1] - 40.0).abs() < 15.0, "{:?}", e.effect);
    // Promotions continue every six months: periods 96 + {3, 4, 9, 10} - 96 → horizon 3, 4, 9, 10.
    assert_eq!(e.future_periods, [3, 4, 9, 10]);
    // The promoted months stand out against the months next to them.
    assert!(
        f.forecast[3] - f.forecast[2] > 50.0,
        "{:?}",
        &f.forecast[..6]
    );
    // Without events the promotions leak into the baseline, so plain months are over-forecast.
    let plain = forecast(
        &y,
        &Options {
            events: vec![],
            ..opts.clone()
        },
    )
    .unwrap();
    let truth_2 = 500.0 + 2.0 * 98.0 + 40.0 * (2.0 * std::f64::consts::PI * 98.0 / 12.0).sin();
    assert!(
        (f.forecast[2] - truth_2).abs() < (plain.forecast[2] - truth_2).abs() + 5.0,
        "{} vs {} (truth {truth_2})",
        f.forecast[2],
        plain.forecast[2]
    );
    // History shows the actual data; intervals move with the effect.
    assert_eq!(f.history[3], y[3].unwrap());
    assert!(f.lower[3] < f.forecast[3] && f.forecast[3] < f.upper[3]);
    assert!(f.notes.iter().any(|n| n.contains("more than 10%")));
}

#[test]
fn events_that_only_happened_in_the_past_do_not_affect_the_forecast_level() {
    let (mut y, _) = promo_series();
    for v in y.iter_mut().skip(40).take(3) {
        *v = v.map(|x| x - 300.0); // a strike
    }
    let strike = Event {
        name: "strike".into(),
        start: 40,
        duration: 3,
        repeat: Repeat::Never,
    };
    let f = forecast(
        &y,
        &Options {
            horizon: 6,
            period_hint: Some(12),
            events: vec![strike],
            ..Options::default()
        },
    )
    .unwrap();
    assert!(
        (f.events[0].effect[0] + 300.0).abs() < 30.0,
        "{:?}",
        f.events[0].effect
    );
    assert!(f.events[0].future_periods.is_empty());
    assert!(f.notes.is_empty());
}

#[test]
fn overlapping_events_are_rejected() {
    let (y, ev) = promo_series();
    let other = Event {
        name: "launch".into(),
        start: 4,
        duration: 1,
        repeat: Repeat::Never,
    };
    let e = forecast(
        &y,
        &Options {
            events: vec![ev, other],
            ..Options::default()
        },
    )
    .unwrap_err();
    assert!(e.to_string().contains("overlap"), "{e}");
}
