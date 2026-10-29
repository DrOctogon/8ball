//! Supported spreadsheet functions and their per-trial implementations.

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Func {
    // logic
    If,
    Ifs,
    Iferror,
    And,
    Or,
    Not,
    Xor,
    True,
    False,
    // math
    Pi,
    Abs,
    Sqrt,
    Exp,
    Ln,
    Log,
    Log10,
    Power,
    Round,
    Roundup,
    Rounddown,
    Int,
    Trunc,
    Mod,
    Sign,
    Ceiling,
    Floor,
    Mround,
    Sin,
    Cos,
    Tan,
    Asin,
    Acos,
    Atan,
    Atan2,
    Sinh,
    Cosh,
    Tanh,
    // aggregates (accept lists)
    Sum,
    Product,
    Average,
    Min,
    Max,
    Count,
    Median,
    Sumproduct,
    // lookup
    Index,
    Choose,
    // finance
    Npv,
    Irr,
    Pmt,
    Pv,
    Fv,
    Nper,
}

impl Func {
    pub const ALL: &'static [Func] = &[
        Func::If,
        Func::Ifs,
        Func::Iferror,
        Func::And,
        Func::Or,
        Func::Not,
        Func::Xor,
        Func::True,
        Func::False,
        Func::Pi,
        Func::Abs,
        Func::Sqrt,
        Func::Exp,
        Func::Ln,
        Func::Log,
        Func::Log10,
        Func::Power,
        Func::Round,
        Func::Roundup,
        Func::Rounddown,
        Func::Int,
        Func::Trunc,
        Func::Mod,
        Func::Sign,
        Func::Ceiling,
        Func::Floor,
        Func::Mround,
        Func::Sin,
        Func::Cos,
        Func::Tan,
        Func::Asin,
        Func::Acos,
        Func::Atan,
        Func::Atan2,
        Func::Sinh,
        Func::Cosh,
        Func::Tanh,
        Func::Sum,
        Func::Product,
        Func::Average,
        Func::Min,
        Func::Max,
        Func::Count,
        Func::Median,
        Func::Sumproduct,
        Func::Index,
        Func::Choose,
        Func::Npv,
        Func::Irr,
        Func::Pmt,
        Func::Pv,
        Func::Fv,
        Func::Nper,
    ];

    pub fn name(self) -> String {
        format!("{self:?}").to_ascii_uppercase()
    }

    pub fn from_name(upper: &str) -> Option<Func> {
        Func::ALL.iter().copied().find(|f| f.name() == upper)
    }

    /// (min, max) argument counts; `None` max = variadic.
    pub fn arity(self) -> (usize, Option<usize>) {
        use Func::*;
        match self {
            True | False | Pi => (0, Some(0)),
            Not | Abs | Sqrt | Exp | Ln | Log10 | Int | Sign | Sin | Cos | Tan | Asin | Acos
            | Atan | Sinh | Cosh | Tanh => (1, Some(1)),
            Atan2 => (2, Some(2)),
            Log | Trunc => (1, Some(2)),
            Round | Roundup | Rounddown | Power | Mod | Ceiling | Floor | Mround | Iferror => {
                (2, Some(2))
            }
            Index => (2, Some(2)),
            If => (2, Some(3)),
            Ifs => (2, None),
            And | Or | Xor | Sum | Product | Average | Min | Max | Count | Median | Sumproduct
            | Irr => (1, None),
            Choose | Npv => (2, None),
            Pmt | Pv | Fv | Nper => (3, Some(5)),
        }
    }

    pub fn check_arity(self, n: usize) -> Result<(), String> {
        let (lo, hi) = self.arity();
        if n < lo || hi.is_some_and(|h| n > h) {
            let expect = match hi {
                Some(h) if h == lo => format!("{lo}"),
                Some(h) => format!("{lo} to {h}"),
                None => format!("at least {lo}"),
            };
            return Err(format!(
                "{} takes {expect} argument(s), got {n}",
                self.name()
            ));
        }
        if self == Func::Ifs && !n.is_multiple_of(2) {
            return Err("IFS takes condition/value pairs".into());
        }
        Ok(())
    }

    /// Whether argument `i` may be a constant list (vector input).
    pub fn accepts_list(self, i: usize) -> bool {
        use Func::*;
        match self {
            Sum | Product | Average | Min | Max | Count | Median | Sumproduct | Irr => true,
            Npv => i >= 1,
            Index => i == 0,
            _ => false,
        }
    }

    /// Evaluate for one trial. `args[i]` holds argument i's values (one value for scalars,
    /// several for lists).
    pub fn apply(self, a: &[&[f64]]) -> f64 {
        use Func::*;
        let x = |i: usize| a[i][0];
        let opt = |i: usize, d: f64| a.get(i).map_or(d, |v| v[0]);
        let all = || a.iter().flat_map(|v| v.iter().copied());
        let truthy = |v: f64| v != 0.0 && !v.is_nan();
        let b = |v: bool| f64::from(u8::from(v));
        match self {
            If => {
                if truthy(x(0)) {
                    x(1)
                } else {
                    opt(2, 0.0)
                }
            }
            Ifs => {
                for pair in a.chunks(2) {
                    if truthy(pair[0][0]) {
                        return pair[1][0];
                    }
                }
                f64::NAN
            }
            Iferror => {
                if x(0).is_finite() {
                    x(0)
                } else {
                    x(1)
                }
            }
            And => b(all().all(truthy)),
            Or => b(all().any(truthy)),
            Xor => b(all().filter(|&v| truthy(v)).count() % 2 == 1),
            Not => b(!truthy(x(0))),
            True => 1.0,
            False => 0.0,
            Pi => std::f64::consts::PI,
            Abs => x(0).abs(),
            Sqrt => x(0).sqrt(),
            Exp => x(0).exp(),
            Ln => x(0).ln(),
            Log10 => x(0).log10(),
            Log => x(0).log(opt(1, 10.0)),
            Power => x(0).powf(x(1)),
            Round => round_with(x(0), x(1), f64::round),
            Roundup => round_with(x(0), x(1), |v| v.abs().ceil().copysign(v)),
            Rounddown => round_with(x(0), x(1), f64::trunc),
            Trunc => round_with(x(0), opt(1, 0.0), f64::trunc),
            Int => x(0).floor(),
            Sin => x(0).sin(),
            Cos => x(0).cos(),
            Tan => x(0).tan(),
            Asin => x(0).asin(),
            Acos => x(0).acos(),
            Atan => x(0).atan(),
            // Excel's ATAN2(x, y) takes x first.
            Atan2 => x(1).atan2(x(0)),
            Sinh => x(0).sinh(),
            Cosh => x(0).cosh(),
            Tanh => x(0).tanh(),
            Mod => {
                let (n, d) = (x(0), x(1));
                if d == 0.0 {
                    f64::NAN
                } else {
                    n - d * (n / d).floor()
                }
            }
            Sign => {
                let v = x(0);
                if v > 0.0 {
                    1.0
                } else if v < 0.0 {
                    -1.0
                } else {
                    0.0
                }
            }
            Ceiling => multiple(x(0), x(1), f64::ceil),
            Floor => multiple(x(0), x(1), f64::floor),
            Mround => multiple(x(0), x(1), f64::round),
            Sum => all().sum(),
            Product => all().product(),
            Average => {
                let (s, n) = all().fold((0.0, 0usize), |(s, n), v| (s + v, n + 1));
                s / n as f64
            }
            Min => all().fold(f64::INFINITY, f64::min),
            Max => all().fold(f64::NEG_INFINITY, f64::max),
            Count => all().filter(|v| v.is_finite()).count() as f64,
            Median => {
                let mut v: Vec<f64> = all().collect();
                v.sort_by(f64::total_cmp);
                let n = v.len();
                if n % 2 == 1 {
                    v[n / 2]
                } else {
                    (v[n / 2 - 1] + v[n / 2]) / 2.0
                }
            }
            Sumproduct => {
                let len = a[0].len();
                if a.iter().any(|v| v.len() != len) {
                    return f64::NAN;
                }
                (0..len)
                    .map(|i| a.iter().map(|v| v[i]).product::<f64>())
                    .sum()
            }
            Index => {
                let k = x(1);
                if k >= 1.0 && k.fract() == 0.0 {
                    a[0].get(k as usize - 1).copied().unwrap_or(f64::NAN)
                } else {
                    f64::NAN
                }
            }
            Choose => {
                let k = x(0);
                if k >= 1.0 && (k as usize) < a.len() {
                    a[k as usize][0]
                } else {
                    f64::NAN
                }
            }
            Npv => {
                let r = x(0);
                a[1..]
                    .iter()
                    .flat_map(|v| v.iter())
                    .enumerate()
                    .map(|(i, v)| v / (1.0 + r).powi(i as i32 + 1))
                    .sum()
            }
            Irr => {
                // IRR(list, guess) when the first argument is a list followed by one scalar;
                // otherwise every argument is a cash flow.
                let (flows, guess): (Vec<f64>, f64) =
                    if a.len() == 2 && a[0].len() > 1 && a[1].len() == 1 {
                        (a[0].to_vec(), a[1][0])
                    } else {
                        (all().collect(), 0.1)
                    };
                irr(&flows, guess)
            }
            Pmt => {
                let (r, n, pv, fv, t) = (x(0), x(1), x(2), opt(3, 0.0), opt(4, 0.0));
                if r == 0.0 {
                    -(pv + fv) / n
                } else {
                    let g = (1.0 + r).powf(n);
                    -(r * (pv * g + fv)) / ((1.0 + r * t) * (g - 1.0))
                }
            }
            Pv => {
                let (r, n, pmt, fv, t) = (x(0), x(1), x(2), opt(3, 0.0), opt(4, 0.0));
                if r == 0.0 {
                    -(fv + pmt * n)
                } else {
                    let g = (1.0 + r).powf(n);
                    -(fv + pmt * (1.0 + r * t) * (g - 1.0) / r) / g
                }
            }
            Fv => {
                let (r, n, pmt, pv, t) = (x(0), x(1), x(2), opt(3, 0.0), opt(4, 0.0));
                if r == 0.0 {
                    -(pv + pmt * n)
                } else {
                    let g = (1.0 + r).powf(n);
                    -(pv * g + pmt * (1.0 + r * t) * (g - 1.0) / r)
                }
            }
            Nper => {
                let (r, pmt, pv, fv, t) = (x(0), x(1), x(2), opt(3, 0.0), opt(4, 0.0));
                if r == 0.0 {
                    -(pv + fv) / pmt
                } else {
                    let k = pmt * (1.0 + r * t);
                    ((k - fv * r) / (k + pv * r)).ln() / (1.0 + r).ln()
                }
            }
        }
    }
}

fn round_with(v: f64, digits: f64, f: fn(f64) -> f64) -> f64 {
    let m = 10f64.powi(digits.trunc() as i32);
    f(v * m) / m
}

fn multiple(v: f64, m: f64, f: fn(f64) -> f64) -> f64 {
    if m == 0.0 { 0.0 } else { f(v / m) * m }
}

/// Internal rate of return by Newton's method with bisection fallback.
fn irr(flows: &[f64], guess: f64) -> f64 {
    let npv = |r: f64| {
        flows
            .iter()
            .enumerate()
            .map(|(i, c)| c / (1.0 + r).powi(i as i32))
            .sum::<f64>()
    };
    let dnpv = |r: f64| {
        flows
            .iter()
            .enumerate()
            .skip(1)
            .map(|(i, c)| -(i as f64) * c / (1.0 + r).powi(i as i32 + 1))
            .sum::<f64>()
    };
    let mut r = guess;
    for _ in 0..50 {
        let (f, d) = (npv(r), dnpv(r));
        if !(d.is_finite() && d != 0.0) {
            break;
        }
        let next = r - f / d;
        if !next.is_finite() || next <= -1.0 {
            break;
        }
        if (next - r).abs() < 1e-12 {
            return next;
        }
        r = next;
    }
    // Bisection on (-0.9999, 10).
    let (mut lo, mut hi) = (-0.9999, 10.0);
    let (flo, fhi) = (npv(lo), npv(hi));
    if !(flo.is_finite() && fhi.is_finite()) || flo.signum() == fhi.signum() {
        return f64::NAN;
    }
    for _ in 0..200 {
        let mid = 0.5 * (lo + hi);
        if npv(mid).signum() == flo.signum() {
            lo = mid
        } else {
            hi = mid
        }
    }
    0.5 * (lo + hi)
}
