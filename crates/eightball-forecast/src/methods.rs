//! Classic time-series methods (Crystal Ball Predictor's list) with parameter optimization.
//!
//! Every method is expressed through two primitives over a history `y`:
//! one-step-ahead fitted values, and an h-step forecast from the end of `y`. Prediction
//! intervals and stochastic paths are produced by feeding simulated observations back into the
//! same recursion, so every method gets consistent, model-based uncertainty.

use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Method {
    SingleMovingAverage,
    DoubleMovingAverage,
    SingleExponentialSmoothing,
    /// Brown's double exponential smoothing (one parameter, linear trend).
    DoubleExponentialSmoothing,
    /// Holt's linear trend with damping (non-seasonal).
    DampedTrend,
    SeasonalAdditive,
    SeasonalMultiplicative,
    HoltWintersAdditive,
    HoltWintersMultiplicative,
    DampedTrendAdditive,
    DampedTrendMultiplicative,
    /// Seasonal ARIMA (orders chosen automatically unless given).
    Arima,
    /// Multiple linear regression on other series (needs regressors).
    Regression,
    /// Local Chronos-Bolt Tiny ONNX foundation model (downloaded on explicit use).
    ChronosBolt,
    /// Equal-weight Chronos/classical ensemble, added automatically when both are requested.
    Ensemble,
    /// Croston's method for intermittent demand (size / interval smoothing).
    Croston,
    /// Syntetos–Boylan approximation: Croston with the (1 − α/2) bias correction.
    Sba,
    /// Teunter–Syntetos–Babai: demand probability smoothed every period.
    Tsb,
    /// Per-lead simplex weights fit on earlier rolling-window folds (ADR-0015).
    LearnedEnsemble,
    /// Constant mean with GARCH(1,1) volatility (returns); only when requested.
    Garch,
    /// Regression on the regressors with seasonal ARIMA errors (needs regressors); only when
    /// requested.
    RegressionArima,
}

impl Method {
    pub const NON_SEASONAL: [Method; 5] = [
        Method::SingleMovingAverage,
        Method::DoubleMovingAverage,
        Method::SingleExponentialSmoothing,
        Method::DoubleExponentialSmoothing,
        Method::DampedTrend,
    ];
    pub const SEASONAL: [Method; 6] = [
        Method::SeasonalAdditive,
        Method::SeasonalMultiplicative,
        Method::HoltWintersAdditive,
        Method::HoltWintersMultiplicative,
        Method::DampedTrendAdditive,
        Method::DampedTrendMultiplicative,
    ];

    pub const INTERMITTENT: [Method; 3] = [Method::Croston, Method::Sba, Method::Tsb];

    pub fn is_intermittent(self) -> bool {
        Method::INTERMITTENT.contains(&self)
    }

    pub fn is_seasonal(self) -> bool {
        Method::SEASONAL.contains(&self)
    }

    pub fn is_multiplicative(self) -> bool {
        matches!(
            self,
            Method::SeasonalMultiplicative
                | Method::HoltWintersMultiplicative
                | Method::DampedTrendMultiplicative
        )
    }

    pub fn label(self) -> &'static str {
        use Method::*;
        match self {
            SingleMovingAverage => "Single moving average",
            DoubleMovingAverage => "Double moving average",
            SingleExponentialSmoothing => "Single exponential smoothing",
            DoubleExponentialSmoothing => "Double exponential smoothing",
            DampedTrend => "Damped trend smoothing",
            SeasonalAdditive => "Seasonal additive",
            SeasonalMultiplicative => "Seasonal multiplicative",
            HoltWintersAdditive => "Holt-Winters additive",
            HoltWintersMultiplicative => "Holt-Winters multiplicative",
            DampedTrendAdditive => "Damped trend additive",
            DampedTrendMultiplicative => "Damped trend multiplicative",
            Arima => "ARIMA",
            Regression => "Multiple linear regression",
            ChronosBolt => "Chronos-Bolt Tiny",
            Ensemble => "Chronos + classical ensemble",
            Croston => "Croston",
            Sba => "Syntetos-Boylan approximation",
            Tsb => "Teunter-Syntetos-Babai",
            LearnedEnsemble => "Learned ensemble",
            Garch => "GARCH(1,1)",
            RegressionArima => "Regression with ARIMA errors",
        }
    }

    /// Fewest observations the method needs for period `m`.
    pub fn min_obs(self, m: usize) -> usize {
        use Method::*;
        match self {
            SingleMovingAverage | SingleExponentialSmoothing => 3,
            DoubleMovingAverage => 6,
            DoubleExponentialSmoothing | DampedTrend => 4,
            SeasonalAdditive | SeasonalMultiplicative => m + 2,
            Arima | Regression | RegressionArima => 10,
            ChronosBolt | Ensemble | LearnedEnsemble => 8,
            Croston | Sba | Tsb => 6,
            Garch => crate::garch::MIN_OBS,
            _ => 2 * m + 2,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Default)]
pub struct Params {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub alpha: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub beta: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gamma: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub phi: Option<f64>,
    /// Moving-average window.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub window: Option<usize>,
    /// Fitted ARIMA coefficients and orders.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub arima: Option<Box<crate::arima::Arima>>,
    /// Fitted GARCH(1,1) parameters.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub garch: Option<crate::garch::Garch>,
    /// Fitted regression with ARIMA errors and its regressor columns (reported in
    /// `Forecast::regression_arima`).
    #[serde(skip)]
    pub reg_arima: Option<Box<crate::arima::XregFit>>,
}

/// A method with concrete parameters and seasonal period.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Spec {
    pub method: Method,
    pub params: Params,
    /// Seasonal period (ignored by non-seasonal methods).
    pub period: usize,
}

impl Spec {
    /// Display name, e.g. "Holt-Winters additive" or "ARIMA(0,1,1)(0,1,1)12".
    pub fn label(&self) -> String {
        match (&self.params.arima, &self.params.reg_arima) {
            (Some(a), _) => a.order.label(),
            // R's wording: "Regression with ARIMA(1,0,0) errors, with mean".
            (None, Some(r)) => {
                let o = r.model.arima.order;
                let term = match (o.constant, o.d + o.sd) {
                    (false, _) => "",
                    (true, 0) => ", with mean",
                    (true, _) => ", with drift",
                };
                let plain = crate::arima::Order {
                    constant: false,
                    ..o
                };
                format!("Regression with {} errors{term}", plain.label())
            }
            (None, None) => self.method.label().to_string(),
        }
    }
}

/// Explicit initial states (for comparison with other implementations).
#[derive(Debug, Clone, Default)]
pub struct Init {
    pub level: f64,
    pub trend: f64,
    pub seasonal: Vec<f64>,
}

#[derive(Clone, Copy, PartialEq)]
enum Trend {
    None,
    Linear,
    Damped,
}

#[derive(Clone, Copy, PartialEq)]
enum Season {
    None,
    Add,
    Mul,
}

fn ets_shape(m: Method) -> (Trend, Season) {
    use Method::*;
    match m {
        SingleExponentialSmoothing => (Trend::None, Season::None),
        DampedTrend => (Trend::Damped, Season::None),
        SeasonalAdditive => (Trend::None, Season::Add),
        SeasonalMultiplicative => (Trend::None, Season::Mul),
        HoltWintersAdditive => (Trend::Linear, Season::Add),
        HoltWintersMultiplicative => (Trend::Linear, Season::Mul),
        DampedTrendAdditive => (Trend::Damped, Season::Add),
        DampedTrendMultiplicative => (Trend::Damped, Season::Mul),
        _ => unreachable!("not an exponential smoothing state model"),
    }
}

fn mean(x: &[f64]) -> f64 {
    x.iter().sum::<f64>() / x.len() as f64
}

/// Heuristic initial states.
///
/// Non-seasonal: level = first value, trend = first difference. Seasonal: classical
/// decomposition of the first (up to four) cycles: a centered 2×m moving average, a straight
/// line fitted to it (level and trend at t = −1, so the first fitted value is the line at t = 0),
/// and seasonal indices averaged by phase and normalized (sum 0 additive, mean 1 multiplicative).
pub fn heuristic_init(method: Method, y: &[f64], m: usize) -> Init {
    let (trend, season) = ets_shape(method);
    if season == Season::None {
        let t = if trend == Trend::None || y.len() < 2 {
            0.0
        } else {
            y[1] - y[0]
        };
        return Init {
            level: y[0],
            trend: t,
            seasonal: vec![],
        };
    }
    let cycles = (y.len() / m).min(4);
    if cycles < 2 {
        let l0 = mean(&y[..m]);
        let seasonal = y[..m]
            .iter()
            .map(|v| {
                if season == Season::Mul {
                    v / l0
                } else {
                    v - l0
                }
            })
            .collect();
        return Init {
            level: l0,
            trend: 0.0,
            seasonal,
        };
    }
    let n = cycles * m;
    let half = m / 2;
    // Centered moving average (2×m for even m).
    let ma: Vec<(usize, f64)> = (half..n - half)
        .filter(|&t| m % 2 == 1 || t + half < n)
        .map(|t| {
            let v = if m.is_multiple_of(2) {
                (0.5 * y[t - half]
                    + y[t + 1 - half..t + half].iter().sum::<f64>()
                    + 0.5 * y[t + half])
                    / m as f64
            } else {
                mean(&y[t - half..=t + half])
            };
            (t, v)
        })
        .collect();
    // Least-squares line through the moving average.
    let k = ma.len() as f64;
    let (st, sv) = ma
        .iter()
        .fold((0.0, 0.0), |(a, b), &(t, v)| (a + t as f64, b + v));
    let (mt, mv) = (st / k, sv / k);
    let (num, den) = ma.iter().fold((0.0, 0.0), |(a, b), &(t, v)| {
        (a + (t as f64 - mt) * (v - mv), b + (t as f64 - mt).powi(2))
    });
    let slope = if den > 0.0 { num / den } else { 0.0 };
    let intercept = mv - slope * mt;
    let mut sums = vec![0.0; m];
    let mut counts = vec![0usize; m];
    for &(t, v) in &ma {
        sums[t % m] += if season == Season::Mul {
            y[t] / v
        } else {
            y[t] - v
        };
        counts[t % m] += 1;
    }
    let mut seasonal: Vec<f64> = sums
        .iter()
        .zip(&counts)
        .map(|(s, &c)| {
            if c > 0 {
                s / c as f64
            } else if season == Season::Mul {
                1.0
            } else {
                0.0
            }
        })
        .collect();
    if season == Season::Mul {
        let avg = mean(&seasonal);
        seasonal.iter_mut().for_each(|x| *x /= avg);
    } else {
        let avg = mean(&seasonal);
        seasonal.iter_mut().for_each(|x| *x -= avg);
    }
    let b0 = if trend == Trend::None { 0.0 } else { slope };
    // Level at t = −1 (models without a trend start at the line's value at t = 0).
    let l0 = if trend == Trend::None {
        intercept
    } else {
        intercept - slope
    };
    Init {
        level: l0,
        trend: b0,
        seasonal,
    }
}

/// Exponential smoothing recursion (error-correction form, as in statsmodels Holt-Winters):
///   ŷ_t = (l + φb) ⊕ s_{t−m}
///   l_t = α·(y_t ⊖ s_{t−m}) + (1−α)(l + φb)
///   b_t = β·(l_t − l) + (1−β)·φb
///   s_t = γ·(y_t ⊖ (l + φb)) + (1−γ)·s_{t−m}
/// where ⊕/⊖ are +/− (additive) or ×/÷ (multiplicative). Returns (fitted, forecast[h]).
pub fn ets(spec: &Spec, y: &[f64], h: usize, init: &Init) -> (Vec<f64>, Vec<f64>) {
    let (trend, season) = ets_shape(spec.method);
    let p = &spec.params;
    let a = p.alpha.unwrap_or(0.5);
    let b_ = p.beta.unwrap_or(0.0);
    let g = p.gamma.unwrap_or(0.0);
    let phi = match trend {
        Trend::None => 0.0,
        Trend::Linear => 1.0,
        Trend::Damped => p.phi.unwrap_or(0.9),
    };
    let m = if season == Season::None {
        0
    } else {
        spec.period
    };
    let n = y.len();
    let mut s = init.seasonal.clone();
    s.resize(m, if season == Season::Mul { 1.0 } else { 0.0 });
    s.reserve(n + h);
    let (mut l, mut b) = (init.level, init.trend);
    let mut fitted = Vec::with_capacity(n);
    for t in 0..n {
        let base = l + phi * b;
        let st = if m > 0 { s[t] } else { 0.0 };
        let yhat = match season {
            Season::None => base,
            Season::Add => base + st,
            Season::Mul => base * st,
        };
        fitted.push(yhat);
        let yt = y[t];
        let nl = match season {
            Season::None => a * yt + (1.0 - a) * base,
            Season::Add => a * (yt - st) + (1.0 - a) * base,
            Season::Mul => a * (yt / st) + (1.0 - a) * base,
        };
        let nb = b_ * (nl - l) + (1.0 - b_) * phi * b;
        if m > 0 {
            s.push(match season {
                Season::Add => g * (yt - base) + (1.0 - g) * st,
                _ => g * (yt / base) + (1.0 - g) * st,
            });
        }
        l = nl;
        b = nb;
    }
    let mut fc = Vec::with_capacity(h);
    let mut damp = 0.0;
    let mut pw = 1.0;
    for k in 1..=h {
        pw *= phi;
        damp += if trend == Trend::Linear { 1.0 } else { pw };
        let base = l + damp * b;
        fc.push(match season {
            Season::None => base,
            Season::Add => base + s[n + (k - 1) % m],
            Season::Mul => base * s[n + (k - 1) % m],
        });
    }
    (fitted, fc)
}

/// One-step fitted values (NaN where undefined) and an h-step forecast.
pub fn run(spec: &Spec, y: &[f64], h: usize) -> (Vec<f64>, Vec<f64>) {
    use Method::*;
    let n = y.len();
    match spec.method {
        SingleMovingAverage => {
            let k = spec.params.window.unwrap_or(3).clamp(1, n.max(1));
            let fitted = (0..n)
                .map(|t| if t >= k { mean(&y[t - k..t]) } else { f64::NAN })
                .collect();
            let last = mean(&y[n.saturating_sub(k)..]);
            (fitted, vec![last; h])
        }
        DoubleMovingAverage => {
            let k = spec.params.window.unwrap_or(3).clamp(2, (n / 2).max(2));
            let m1: Vec<f64> = (0..n)
                .map(|t| {
                    if t + 1 >= k {
                        mean(&y[t + 1 - k..=t])
                    } else {
                        f64::NAN
                    }
                })
                .collect();
            let m2: Vec<f64> = (0..n)
                .map(|t| {
                    if t + 2 >= 2 * k {
                        mean(&m1[t + 1 - k..=t])
                    } else {
                        f64::NAN
                    }
                })
                .collect();
            let level = |t: usize| 2.0 * m1[t] - m2[t];
            let slope = |t: usize| 2.0 / (k as f64 - 1.0) * (m1[t] - m2[t]);
            let fitted = (0..n)
                .map(|t| {
                    if t >= 1 && !m2[t - 1].is_nan() {
                        level(t - 1) + slope(t - 1)
                    } else {
                        f64::NAN
                    }
                })
                .collect();
            let fc = (1..=h)
                .map(|j| level(n - 1) + slope(n - 1) * j as f64)
                .collect();
            (fitted, fc)
        }
        DoubleExponentialSmoothing => {
            let a = spec.params.alpha.unwrap_or(0.3);
            let (mut s1, mut s2) = (y[0], y[0]);
            let mut fitted = Vec::with_capacity(n);
            for &v in y {
                let level = 2.0 * s1 - s2;
                let trend = a / (1.0 - a) * (s1 - s2);
                fitted.push(level + trend);
                s1 = a * v + (1.0 - a) * s1;
                s2 = a * s1 + (1.0 - a) * s2;
            }
            let (level, trend) = (2.0 * s1 - s2, a / (1.0 - a) * (s1 - s2));
            (fitted, (1..=h).map(|j| level + trend * j as f64).collect())
        }
        // Regression, TSFMs and ensembles are evaluated in `crate::forecast`.
        Regression | ChronosBolt | Ensemble | LearnedEnsemble => {
            (vec![f64::NAN; n], vec![f64::NAN; h])
        }
        Croston | Sba | Tsb => crate::intermittent::run(spec, y, h),
        Garch => match &spec.params.garch {
            Some(g) => (vec![g.mu; n], vec![g.mu; h]),
            None => (vec![f64::NAN; n], vec![f64::NAN; h]),
        },
        // Fitted in `crate::forecast`; a missing regressor value leaves the forecast undefined.
        RegressionArima => spec
            .params
            .reg_arima
            .as_ref()
            .and_then(|r| r.forecast(y, h).ok())
            .unwrap_or_else(|| (vec![f64::NAN; n], vec![f64::NAN; h])),
        Arima => match &spec.params.arima {
            Some(a) => {
                let f = crate::arima::forecast(a, y, h);
                (f.fitted, f.forecast)
            }
            None => (
                vec![f64::NAN; n],
                vec![y.last().copied().unwrap_or(f64::NAN); h],
            ),
        },
        _ => ets(spec, y, h, &heuristic_init(spec.method, y, spec.period)),
    }
}

/// Sum of squared one-step errors (skipping undefined fitted values).
pub fn sse(spec: &Spec, y: &[f64]) -> f64 {
    let (fitted, _) = run(spec, y, 0);
    let s: f64 = y
        .iter()
        .zip(&fitted)
        .filter(|(_, f)| f.is_finite())
        .map(|(a, f)| (a - f).powi(2))
        .sum();
    if s.is_finite() { s } else { f64::INFINITY }
}

/// Minimize `f` over the unit hypercube's interior with Nelder–Mead on logit-transformed
/// coordinates (several starts). Returns the best point in (0, 1)^d.
fn nelder_mead(d: usize, f: impl Fn(&[f64]) -> f64, starts: &[Vec<f64>]) -> Vec<f64> {
    let sig = |u: f64| 1.0 / (1.0 + (-u).exp());
    let logit = |p: f64| (p / (1.0 - p)).ln();
    let g = |u: &[f64]| f(&u.iter().map(|&x| sig(x)).collect::<Vec<_>>());
    let mut best: (Vec<f64>, f64) = (vec![0.5; d], f64::INFINITY);
    for s in starts {
        let x0: Vec<f64> = s
            .iter()
            .map(|&p| logit(p.clamp(1e-3, 1.0 - 1e-3)))
            .collect();
        let mut simplex: Vec<(Vec<f64>, f64)> = (0..=d)
            .map(|i| {
                let mut x = x0.clone();
                if i > 0 {
                    x[i - 1] += 1.0;
                }
                let v = g(&x);
                (x, v)
            })
            .collect();
        for _ in 0..400 * d {
            simplex.sort_by(|a, b| a.1.total_cmp(&b.1));
            if (simplex[d].1 - simplex[0].1).abs() <= 1e-12 * (1.0 + simplex[0].1.abs()) {
                break;
            }
            let c: Vec<f64> = (0..d)
                .map(|j| simplex[..d].iter().map(|p| p.0[j]).sum::<f64>() / d as f64)
                .collect();
            let at = |t: f64| {
                c.iter()
                    .zip(&simplex[d].0)
                    .map(|(ci, wi)| ci + t * (wi - ci))
                    .collect::<Vec<f64>>()
            };
            let r = at(-1.0);
            let fr = g(&r);
            if fr < simplex[0].1 {
                let e = at(-2.0);
                let fe = g(&e);
                simplex[d] = if fe < fr { (e, fe) } else { (r, fr) };
            } else if fr < simplex[d - 1].1 {
                simplex[d] = (r, fr);
            } else {
                let k = at(0.5);
                let fk = g(&k);
                if fk < simplex[d].1 {
                    simplex[d] = (k, fk);
                } else {
                    let b0 = simplex[0].0.clone();
                    for p in simplex.iter_mut().skip(1) {
                        p.0 =
                            p.0.iter()
                                .zip(&b0)
                                .map(|(x, b)| b + 0.5 * (x - b))
                                .collect();
                        p.1 = g(&p.0);
                    }
                }
            }
        }
        simplex.sort_by(|a, b| a.1.total_cmp(&b.1));
        if simplex[0].1 < best.1 {
            best = (simplex[0].0.iter().map(|&x| sig(x)).collect(), simplex[0].1);
        }
    }
    best.0
}

/// Range for the damping parameter φ (statsmodels' bounds; Hyndman's forecast package uses an
/// upper bound of 0.98).
const PHI: (f64, f64) = (0.8, 0.995);

/// Fit a method's parameters by minimizing in-sample one-step squared error (ARIMA: by
/// maximum likelihood, with automatic order selection).
pub fn fit(method: Method, y: &[f64], period: usize) -> Spec {
    fit_with(method, y, period, None, crate::arima::Search::Exact)
}

/// `fit`, with fixed ARIMA orders or the automatic search mode.
pub fn fit_with(
    method: Method,
    y: &[f64],
    period: usize,
    order: Option<crate::arima::Order>,
    search: crate::arima::Search,
) -> Spec {
    use Method::*;
    let base = Spec {
        method,
        params: Params::default(),
        period,
    };
    match method {
        Regression | ChronosBolt | Ensemble | LearnedEnsemble | RegressionArima => base,
        Garch => Spec {
            params: Params {
                garch: crate::garch::fit(y),
                ..Params::default()
            },
            ..base
        },
        Arima => {
            let a = match order {
                Some(o) => crate::arima::fit(o, y),
                None => crate::arima::auto_with(y, period, search),
            };
            Spec {
                params: Params {
                    arima: a.map(Box::new),
                    ..Params::default()
                },
                ..base
            }
        }
        SingleMovingAverage | DoubleMovingAverage => {
            let max = if method == SingleMovingAverage {
                (y.len() / 3).max(1)
            } else {
                (y.len() / 4).max(2)
            };
            let lo = if method == SingleMovingAverage { 1 } else { 2 };
            (lo..=max.clamp(lo, 24))
                .map(|k| Spec {
                    params: Params {
                        window: Some(k),
                        ..Params::default()
                    },
                    ..base
                })
                .min_by(|a, b| mean_sq(a, y).total_cmp(&mean_sq(b, y)))
                .unwrap_or(base)
        }
        _ => {
            let names: &[&str] = match method {
                SingleExponentialSmoothing | DoubleExponentialSmoothing | Croston | Sba => {
                    &["alpha"]
                }
                Tsb => &["alpha", "beta"],
                DampedTrend => &["alpha", "beta", "phi"],
                SeasonalAdditive | SeasonalMultiplicative => &["alpha", "gamma"],
                HoltWintersAdditive | HoltWintersMultiplicative => &["alpha", "beta", "gamma"],
                _ => &["alpha", "beta", "gamma", "phi"],
            };
            let make = |u: &[f64]| {
                let mut p = Params::default();
                for (name, &v) in names.iter().zip(u) {
                    let v = v.clamp(1e-4, 1.0 - 1e-4);
                    match *name {
                        "alpha" => p.alpha = Some(v),
                        "beta" => p.beta = Some(v),
                        "gamma" => p.gamma = Some(v),
                        _ => p.phi = Some(PHI.0 + (PHI.1 - PHI.0) * v),
                    }
                }
                Spec { params: p, ..base }
            };
            let d = names.len();
            let starts: Vec<Vec<f64>> = [0.1, 0.3, 0.6].iter().map(|&s| vec![s; d]).collect();
            make(&nelder_mead(d, |u| sse(&make(u), y), &starts))
        }
    }
}

/// Mean squared one-step error over defined fitted values (comparable across window sizes).
fn mean_sq(spec: &Spec, y: &[f64]) -> f64 {
    let (fitted, _) = run(spec, y, 0);
    let e: Vec<f64> = y
        .iter()
        .zip(&fitted)
        .filter(|(_, f)| f.is_finite())
        .map(|(a, f)| (a - f).powi(2))
        .collect();
    if e.is_empty() {
        f64::INFINITY
    } else {
        mean(&e)
    }
}

/// Error measures (Crystal Ball Predictor's set plus MASE, CRPS and WAPE).
#[derive(Debug, Clone, Copy, Serialize)]
pub struct Metrics {
    pub rmse: f64,
    pub mad: f64,
    pub mape: f64,
    /// Theil's U (U2): < 1 means better than a naive no-change forecast.
    pub theils_u: f64,
    /// Durbin–Watson statistic of the residuals (≈ 2: no lag-1 autocorrelation).
    pub durbin_watson: f64,
    /// Mean absolute scaled error: MAD over the in-sample (seasonal) naive forecast's MAD.
    pub mase: f64,
    /// Continuous ranked probability score of Gaussian predictive distributions with the
    /// errors' RMSE as spread (a proper score of the whole forecast distribution).
    pub crps: f64,
    /// Weighted absolute percentage error: Σ|error| / Σ|actual|, in percent.
    pub wape: f64,
    /// Symmetric MAPE: mean of 200·|error| / (|actual| + |forecast|), in percent (0–200);
    /// pairs where both are zero are skipped.
    pub smape: f64,
    pub n: usize,
    /// Σ|actual| over the scored pairs, so WAPE can be pooled across series.
    #[serde(skip)]
    pub abs_actual: f64,
    /// Σ|error| over scored pairs, retained even when ranking metrics are lead averages.
    #[serde(skip)]
    pub abs_error: f64,
    /// Sum and count of sMAPE terms, so sMAPE can be pooled across series.
    #[serde(skip)]
    pub smape_sum: f64,
    #[serde(skip)]
    pub smape_n: usize,
}

impl Metrics {
    /// No scored pairs: every measure undefined, so the method can never rank first.
    pub fn undefined() -> Metrics {
        metrics(&[], &[], &[])
    }
}

/// Metrics over aligned (actual, predicted) pairs. `prev` gives the previous actual for each
/// pair (for Theil's U); pairs with non-finite predictions are skipped.
pub fn metrics(actual: &[f64], predicted: &[f64], prev: &[f64]) -> Metrics {
    let mut e = Vec::new();
    let (mut ape, mut nape) = (0.0, 0usize);
    let (mut un, mut ud) = (0.0, 0.0);
    let mut abs_actual = 0.0;
    let (mut smape_sum, mut smape_n) = (0.0, 0usize);
    for i in 0..actual.len() {
        let (a, p) = (actual[i], predicted[i]);
        if !p.is_finite() {
            continue;
        }
        e.push(a - p);
        abs_actual += a.abs();
        if a.abs() + p.abs() > 0.0 {
            smape_sum += 200.0 * (a - p).abs() / (a.abs() + p.abs());
            smape_n += 1;
        }
        if a != 0.0 {
            ape += ((a - p) / a).abs();
            nape += 1;
        }
        let q = prev[i];
        if q != 0.0 && q.is_finite() {
            un += ((p - a) / q).powi(2);
            ud += ((a - q) / q).powi(2);
        }
    }
    let n = e.len();
    if n == 0 {
        return Metrics {
            rmse: f64::NAN,
            mad: f64::NAN,
            mape: f64::NAN,
            theils_u: f64::NAN,
            durbin_watson: f64::NAN,
            mase: f64::NAN,
            crps: f64::NAN,
            wape: f64::NAN,
            smape: f64::NAN,
            n,
            abs_actual,
            abs_error: 0.0,
            smape_sum,
            smape_n,
        };
    }
    let ss: f64 = e.iter().map(|x| x * x).sum();
    let dw = if ss > 0.0 {
        e.windows(2).map(|w| (w[1] - w[0]).powi(2)).sum::<f64>() / ss
    } else {
        f64::NAN
    };
    let rmse = (ss / n as f64).sqrt();
    let crps = if rmse > 0.0 {
        // CRPS(N(0, σ²), e) = σ [z (2Φ(z) − 1) + 2φ(z) − 1/√π], z = e/σ.
        let norm = statrs::distribution::Normal::standard();
        use statrs::distribution::{Continuous, ContinuousCDF};
        e.iter()
            .map(|x| {
                let z = x / rmse;
                rmse * (z * (2.0 * norm.cdf(z) - 1.0) + 2.0 * norm.pdf(z)
                    - 1.0 / std::f64::consts::PI.sqrt())
            })
            .sum::<f64>()
            / n as f64
    } else {
        0.0
    };
    let abs_error: f64 = e.iter().map(|x| x.abs()).sum();
    Metrics {
        rmse,
        mase: f64::NAN,
        crps,
        wape: if abs_actual > 0.0 {
            100.0 * abs_error / abs_actual
        } else {
            f64::NAN
        },
        smape: if smape_n > 0 {
            smape_sum / smape_n as f64
        } else {
            f64::NAN
        },
        smape_sum,
        smape_n,
        abs_actual,
        abs_error,
        mad: abs_error / n as f64,
        mape: if nape > 0 {
            100.0 * ape / nape as f64
        } else {
            f64::NAN
        },
        theils_u: if ud > 0.0 { (un / ud).sqrt() } else { f64::NAN },
        durbin_watson: dw,
        n,
    }
}

/// In-sample one-step metrics.
pub fn fit_metrics(spec: &Spec, y: &[f64]) -> (Metrics, Vec<f64>) {
    let (fitted, _) = run(spec, y, 0);
    let prev: Vec<f64> = (0..y.len())
        .map(|t| if t == 0 { f64::NAN } else { y[t - 1] })
        .collect();
    (metrics(y, &fitted, &prev), fitted)
}

/// Simulated future paths: each step adds a bootstrapped one-step residual to the method's
/// forecast and feeds it back as an observation. Deterministic for a given `seed`.
pub fn paths(spec: &Spec, y: &[f64], h: usize, n_paths: usize, seed: u64) -> Vec<Vec<f64>> {
    if spec.method.is_intermittent() {
        return crate::intermittent::paths(spec, y, h, n_paths, seed);
    }
    if let Some(a) = &spec.params.arima {
        return crate::arima::paths(a, y, h, n_paths, seed);
    }
    if let Some(g) = &spec.params.garch {
        return crate::garch::paths(g, y, h, n_paths, seed);
    }
    if let Some(r) = &spec.params.reg_arima {
        return r.paths(y, h, n_paths, seed);
    }
    let (fitted, _) = run(spec, y, 0);
    let resid = centred(
        y.iter()
            .zip(&fitted)
            .filter(|(_, f)| f.is_finite())
            .map(|(a, f)| a - f)
            .collect(),
    );
    let stream =
        eightball_stats::rng::Stream::new(seed, eightball_stats::rng::stream_id("forecast/paths"));
    paths_with(spec, y, h, n_paths, &|p, k| {
        if resid.is_empty() {
            0.0
        } else {
            let u = stream.uniform((p * h + k) as u64, 0);
            resid[((u * resid.len() as f64) as usize).min(resid.len() - 1)]
        }
    })
}

/// Residuals minus their mean, for bootstrapping shocks: point forecasts assume zero-mean
/// errors, so a non-zero mean would pull path means off the forecast (as R forecast's
/// `simulate(bootstrap = TRUE)`; the spread is kept, not rescaled).
pub(crate) fn centred(mut resid: Vec<f64>) -> Vec<f64> {
    let mean = resid.iter().sum::<f64>() / resid.len().max(1) as f64;
    resid.iter_mut().for_each(|r| *r -= mean);
    resid
}

/// In-sample one-step residuals aligned with `y` (NaN where the method has no prediction).
pub fn residuals(spec: &Spec, y: &[f64]) -> Vec<f64> {
    run(spec, y, 0)
        .0
        .iter()
        .zip(y)
        .map(|(f, a)| if f.is_finite() { a - f } else { f64::NAN })
        .collect()
}

/// Paths driven by caller-chosen shocks: `shock(path, step)` is added to each one-step
/// forecast and fed back as an observation. Used for joint (cross-series) bootstraps.
pub fn paths_with(
    spec: &Spec,
    y: &[f64],
    h: usize,
    n_paths: usize,
    shock: &dyn Fn(usize, usize) -> f64,
) -> Vec<Vec<f64>> {
    if let Some(a) = &spec.params.arima {
        return crate::arima::paths_with(a, y, h, n_paths, shock);
    }
    let mut out = Vec::with_capacity(n_paths);
    let mut hist = y.to_vec();
    for p in 0..n_paths {
        hist.truncate(y.len());
        let mut path = Vec::with_capacity(h);
        for k in 0..h {
            let next = run(spec, &hist, 1).1[0];
            let e = shock(p, k);
            let mut v = next + e;
            // Multiplicative methods are defined for positive data only.
            if spec.method.is_multiplicative() && v <= 0.0 {
                v = next.max(f64::MIN_POSITIVE);
            }
            hist.push(v);
            path.push(v);
        }
        out.push(path);
    }
    out
}
