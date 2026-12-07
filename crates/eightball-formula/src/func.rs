//! Supported spreadsheet functions and their per-trial implementations.

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Func {
    // logic
    If,
    Ifs,
    Iferror,
    /// IFNA(value, fallback): `fallback` when `value` is missing (NaN).
    Ifna,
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
    /// STDEV (sample standard deviation; STDEV.S is the same function).
    Stdev,
    /// STDEV.S
    StdevS,
    /// STDEV.P (population standard deviation)
    StdevP,
    // conditional aggregates: ranges and criteria, evaluated by [`conditional`]
    /// SUMIF(range, criterion, [sum_range])
    Sumif,
    /// SUMIFS(sum_range, range1, criterion1, …)
    Sumifs,
    /// COUNTIF(range, criterion)
    Countif,
    /// COUNTIFS(range1, criterion1, …)
    Countifs,
    /// AVERAGEIFS(average_range, range1, criterion1, …)
    Averageifs,
    /// MINIFS(min_range, range1, criterion1, …)
    Minifs,
    /// MAXIFS(max_range, range1, criterion1, …)
    Maxifs,
    // statistical
    /// NORMSDIST(z): standard normal CDF.
    Normsdist,
    /// NORM.S.DIST(z, cumulative): standard normal CDF or density.
    NormSDist,
    // lookup
    /// INDEX(list, k), INDEX(table, row, [column]); see [`index`].
    Index,
    /// MATCH(key, range, [type]); see [`find`].
    Match,
    Choose,
    /// VLOOKUP(key, table, column, [approximate]); evaluated by [`lookup`].
    Vlookup,
    /// HLOOKUP(key, table, row, [approximate]); evaluated by [`lookup`].
    Hlookup,
    /// `TABLE(columns, cells…)`, row-major: the value of a table input whose cells name other
    /// nodes (`InputValue::RefTable`). Built by the compiler, not callable from formulas (not in
    /// [`Func::ALL`]).
    Table,
    // dates: Excel serial numbers in the 1900 date system, see [`ymd`]
    Year,
    Month,
    Day,
    /// DATE(year, month, day)
    Date,
    /// EDATE(start, months)
    Edate,
    /// EOMONTH(start, months)
    Eomonth,
    /// DAYS(end, start)
    Days,
    /// WEEKDAY(serial, [type])
    Weekday,
    /// NETWORKDAYS(start, end, [holidays…])
    Networkdays,
    // finance
    Npv,
    Irr,
    Pmt,
    Pv,
    Fv,
    Nper,
    /// NA(): Excel's #N/A, a missing value (NaN).
    Na,
    // text: evaluated by [`crate::text::call`]
    Left,
    Right,
    Mid,
    Len,
    Upper,
    Lower,
    Trim,
    Value,
    /// TEXT(number, format) with a constant format, see [`crate::text::TextFormat`].
    Text,
    Concatenate,
}

impl Func {
    pub const ALL: &'static [Func] = &[
        Func::If,
        Func::Ifs,
        Func::Iferror,
        Func::Ifna,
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
        Func::Stdev,
        Func::StdevS,
        Func::StdevP,
        Func::Sumif,
        Func::Sumifs,
        Func::Countif,
        Func::Countifs,
        Func::Averageifs,
        Func::Minifs,
        Func::Maxifs,
        Func::Normsdist,
        Func::NormSDist,
        Func::Index,
        Func::Match,
        Func::Choose,
        Func::Vlookup,
        Func::Hlookup,
        Func::Year,
        Func::Month,
        Func::Day,
        Func::Date,
        Func::Edate,
        Func::Eomonth,
        Func::Days,
        Func::Weekday,
        Func::Networkdays,
        Func::Npv,
        Func::Irr,
        Func::Pmt,
        Func::Pv,
        Func::Fv,
        Func::Nper,
        Func::Na,
        Func::Left,
        Func::Right,
        Func::Mid,
        Func::Len,
        Func::Upper,
        Func::Lower,
        Func::Trim,
        Func::Value,
        Func::Text,
        Func::Concatenate,
    ];

    /// The Excel name, e.g. `SUM` or `NORM.S.DIST`.
    pub fn name(self) -> String {
        match self {
            Func::StdevS => "STDEV.S".into(),
            Func::StdevP => "STDEV.P".into(),
            Func::NormSDist => "NORM.S.DIST".into(),
            _ => format!("{self:?}").to_ascii_uppercase(),
        }
    }

    pub fn from_name(upper: &str) -> Option<Func> {
        Func::ALL.iter().copied().find(|f| f.name() == upper)
    }

    /// (min, max) argument counts; `None` max = variadic.
    pub fn arity(self) -> (usize, Option<usize>) {
        use Func::*;
        match self {
            True | False | Pi | Na => (0, Some(0)),
            Not | Abs | Sqrt | Exp | Ln | Log10 | Int | Sign | Sin | Cos | Tan | Asin | Acos
            | Atan | Sinh | Cosh | Tanh | Normsdist | Year | Month | Day => (1, Some(1)),
            Date | Mid => (3, Some(3)),
            Len | Upper | Lower | Trim | Value => (1, Some(1)),
            Left | Right => (1, Some(2)),
            Text => (2, Some(2)),
            Concatenate => (1, None),
            Edate | Eomonth | Days => (2, Some(2)),
            Weekday => (1, Some(2)),
            Networkdays => (2, None),
            Atan2 | NormSDist => (2, Some(2)),
            Vlookup | Hlookup => (3, Some(4)),
            Table => (1, None),
            Log | Trunc => (1, Some(2)),
            Round | Roundup | Rounddown | Power | Mod | Ceiling | Floor | Mround | Iferror
            | Ifna => (2, Some(2)),
            Index | Match => (2, Some(3)),
            If => (2, Some(3)),
            Ifs => (2, None),
            And | Or | Xor | Sum | Product | Average | Min | Max | Count | Median | Sumproduct
            | Stdev | StdevS | StdevP | Irr => (1, None),
            Choose | Npv => (2, None),
            Pmt | Pv | Fv | Nper => (3, Some(5)),
            Sumif => (2, Some(3)),
            Countif => (2, Some(2)),
            Countifs => (2, None),
            Sumifs | Averageifs | Minifs | Maxifs => (3, None),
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
        if self == Func::Countifs && !n.is_multiple_of(2) {
            return Err("COUNTIFS takes range/criterion pairs".into());
        }
        if matches!(
            self,
            Func::Sumifs | Func::Averageifs | Func::Minifs | Func::Maxifs
        ) && n.is_multiple_of(2)
        {
            return Err(format!(
                "{} takes a range, then range/criterion pairs",
                self.name()
            ));
        }
        Ok(())
    }

    /// Whether source argument `i` (as written) is a criterion of a conditional aggregate.
    pub fn is_criterion(self, i: usize) -> bool {
        use Func::*;
        match self {
            Sumif | Countif => i == 1,
            Countifs => i % 2 == 1,
            Sumifs | Averageifs | Minifs | Maxifs => i >= 2 && i.is_multiple_of(2),
            _ => false,
        }
    }

    /// Whether argument `i` of the compiled call is a range of a conditional aggregate (a list,
    /// table or per-period value). Compiled, each criterion is two arguments (see [`Criterion`]).
    pub fn is_range(self, i: usize) -> bool {
        use Func::*;
        match self {
            Sumif => i == 0 || i == 3,
            Countif | Countifs => i.is_multiple_of(3),
            Sumifs | Averageifs | Minifs | Maxifs => i == 0 || i % 3 == 1,
            _ => false,
        }
    }

    /// Whether argument `i` may be a constant list (vector input).
    pub fn accepts_list(self, i: usize) -> bool {
        use Func::*;
        match self {
            And | Or | Xor | Sum | Product | Average | Min | Max | Count | Median | Sumproduct
            | Stdev | StdevS | StdevP | Irr => true,
            Npv => i >= 1,
            Networkdays => i >= 2,
            Index => i == 0,
            Match => i == 1,
            Sumif | Sumifs | Countif | Countifs | Averageifs | Minifs | Maxifs => self.is_range(i),
            _ => false,
        }
    }

    /// Evaluate for one trial. `args[i]` holds argument i's values (one value for scalars,
    /// several for lists). VLOOKUP and HLOOKUP take a table and go through [`lookup`].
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
            Ifna => {
                if x(0).is_nan() {
                    x(1)
                } else {
                    x(0)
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
            Stdev | StdevS => std_dev(all(), 1.0),
            StdevP => std_dev(all(), 0.0),
            Normsdist => normal_cdf(x(0)),
            NormSDist => {
                let (z, cumulative) = (x(0), x(1));
                if cumulative.is_nan() {
                    f64::NAN
                } else if truthy(cumulative) {
                    normal_cdf(z)
                } else {
                    (-0.5 * z * z).exp() / (2.0 * std::f64::consts::PI).sqrt()
                }
            }
            Vlookup | Hlookup | Table | Na | Match => f64::NAN,
            // Text functions: [`crate::text::call`].
            Left | Right | Mid | Len | Upper | Lower | Trim | Value | Text | Concatenate => {
                f64::NAN
            }
            Year => ymd(x(0)).map_or(f64::NAN, |(y, _, _)| y as f64),
            Month => ymd(x(0)).map_or(f64::NAN, |(_, m, _)| m as f64),
            Day => ymd(x(0)).map_or(f64::NAN, |(_, _, d)| d as f64),
            Date => date(x(0), x(1), x(2)),
            Edate => edate(x(0), x(1), false),
            Eomonth => edate(x(0), x(1), true),
            Days => x(0) - x(1),
            Weekday => weekday(x(0), opt(1, 1.0)),
            Networkdays => networkdays(x(0), x(1), a[2..].iter().flat_map(|v| v.iter().copied())),
            Sumif | Sumifs | Countif | Countifs | Averageifs | Minifs | Maxifs => f64::NAN,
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

/// VLOOKUP (`horizontal` false) or HLOOKUP of one trial with Excel semantics on numbers: key
/// column (row) 1, result from column (row) `index` (truncated to an integer); `approximate`
/// non-zero = the last key <= `key` (the key column must be sorted ascending, which the
/// compiler checks), zero = the first key equal to `key`. Not found or a bad index → NaN.
pub fn lookup(table: &[Vec<f64>], horizontal: bool, key: f64, index: f64, approximate: f64) -> f64 {
    let cell = |r: usize, c: usize| {
        table
            .get(r)
            .and_then(|row| row.get(c))
            .copied()
            .unwrap_or(f64::NAN)
    };
    let width = table.first().map_or(0, Vec::len);
    lookup_cells(
        table.len(),
        width,
        cell,
        horizontal,
        key,
        index,
        approximate,
    )
}

/// [`lookup`] on a `rows` × `cols` table read through `cell(row, column)`. For a table with
/// node references the keys are not checked for order: an unsorted key column gives an
/// arbitrary row under approximate match, as in Excel.
pub fn lookup_cells(
    rows: usize,
    cols: usize,
    cell: impl Fn(usize, usize) -> f64,
    horizontal: bool,
    key: f64,
    index: f64,
    approximate: f64,
) -> f64 {
    let at = |i: usize, j: usize| {
        if horizontal { cell(j, i) } else { cell(i, j) }
    };
    let (keys, across) = if horizontal {
        (cols, rows)
    } else {
        (rows, cols)
    };
    let index = index.trunc();
    if key.is_nan() || approximate.is_nan() || !(index >= 1.0 && index <= across as f64) {
        return f64::NAN;
    }
    let found = if approximate != 0.0 {
        // Binary search for the first key > `key`; ties resolve to the last equal key, as in Excel.
        let (mut lo, mut hi) = (0, keys);
        while lo < hi {
            let mid = (lo + hi) / 2;
            if at(mid, 0) <= key {
                lo = mid + 1;
            } else {
                hi = mid;
            }
        }
        lo.checked_sub(1)
    } else {
        (0..keys).find(|&i| at(i, 0) == key)
    };
    found.map_or(f64::NAN, |i| at(i, index as usize - 1))
}

/// MATCH of `key` in the `len` values `at(0)`, `at(1)`, …: the 1-based position of the first
/// value equal to `key` (`kind` 0), else, on values sorted ascending (`kind` > 0), of the last
/// value ≤ `key`, or sorted descending (`kind` < 0) the last value ≥ `key`, found by binary
/// search as Excel does (an unsorted range gives an arbitrary position). Not found: NaN (#N/A).
pub fn find(len: usize, at: impl Fn(usize) -> f64, key: f64, kind: f64) -> f64 {
    if key.is_nan() || kind.is_nan() {
        return f64::NAN;
    }
    let kind = kind.trunc();
    let found = if kind == 0.0 {
        (0..len).find(|&i| at(i) == key)
    } else {
        // First position past the run of values on the key's side.
        let before = |v: f64| if kind > 0.0 { v <= key } else { v >= key };
        let (mut lo, mut hi) = (0, len);
        while lo < hi {
            let mid = (lo + hi) / 2;
            if before(at(mid)) {
                lo = mid + 1;
            } else {
                hi = mid;
            }
        }
        lo.checked_sub(1)
    };
    found.map_or(f64::NAN, |i| (i + 1) as f64)
}

/// INDEX of a `rows` × `cols` range read through `cell(row, column)`: `row` and `column`
/// (truncated, 1-based) pick a cell; with one index (`column` `None`) a one-row or one-column
/// range is indexed along its length. Outside the range, a 0 index (a whole row or column) or one
/// index on a 2-D range: NaN.
pub fn index(
    rows: usize,
    cols: usize,
    cell: impl Fn(usize, usize) -> f64,
    row: f64,
    column: Option<f64>,
) -> f64 {
    let (r, c) = match column {
        Some(c) => (row, c),
        None if rows == 1 => (1.0, row),
        None if cols == 1 => (row, 1.0),
        None => return f64::NAN,
    };
    let (r, c) = (r.trunc(), c.trunc());
    if r >= 1.0 && c >= 1.0 && r <= rows as f64 && c <= cols as f64 {
        cell(r as usize - 1, c as usize - 1)
    } else {
        f64::NAN
    }
}

/// The last serial number Excel has: 9999-12-31.
const MAX_SERIAL: i64 = 2_958_465;

/// Days since 1970-01-01 of a proleptic Gregorian date (H. Hinnant's `days_from_civil`).
fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * ((m + 9) % 12) + 2) / 5 + d - 1;
    era * 146_097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719_468
}

/// The date of a day count since 1970-01-01 (H. Hinnant's `civil_from_days`).
fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + i64::from(m <= 2), m, d)
}

/// Excel's 1900 date system: serial 1 is 1900-01-01 and, as in Lotus 1-2-3, 1900 is a leap year,
/// so serial 60 is 1900-02-29 and serials from 61 (1900-03-01) count real days from 1899-12-30.
/// Serial 0 is "1900-01-00". The (year, month, day) of a serial (time of day dropped); `None`
/// below 0 or past 9999-12-31.
pub fn ymd(serial: f64) -> Option<(i64, i64, i64)> {
    if !(serial >= 0.0 && serial < (MAX_SERIAL + 1) as f64) {
        return None;
    }
    Some(match serial.trunc() as i64 {
        0 => (1900, 1, 0),
        60 => (1900, 2, 29),
        s if s < 60 => civil_from_days(days_from_civil(1899, 12, 31) + s),
        s => civil_from_days(days_from_civil(1899, 12, 30) + s),
    })
}

/// The serial of the first day of month `m` of year `y` (`m` may be outside 1–12).
fn month_start(y: i64, m: i64) -> i64 {
    let t = y * 12 + m - 1;
    let (y, m) = (t.div_euclid(12), t.rem_euclid(12) + 1);
    let epoch = if (y, m) < (1900, 3) {
        days_from_civil(1899, 12, 31)
    } else {
        days_from_civil(1899, 12, 30)
    };
    days_from_civil(y, m, 1) - epoch
}

fn serial(s: i64) -> f64 {
    if (0..=MAX_SERIAL).contains(&s) {
        s as f64
    } else {
        f64::NAN
    }
}

/// A whole number of months or days small enough for date arithmetic.
fn whole(v: f64) -> Option<i64> {
    (v.abs() < 1e9).then(|| v.trunc() as i64)
}

/// DATE(year, month, day): years 0–1899 are 1900–3799; months and days carry over.
fn date(y: f64, m: f64, d: f64) -> f64 {
    let (Some(y), Some(m), Some(d)) = (whole(y), whole(m), whole(d)) else {
        return f64::NAN;
    };
    if !(0..10_000).contains(&y) {
        return f64::NAN;
    }
    let y = if y < 1900 { y + 1900 } else { y };
    serial(month_start(y, m) + d - 1)
}

/// EDATE(start, months): the same day `months` later, at most the month's last day; with
/// `end`, EOMONTH: that month's last day.
fn edate(start: f64, months: f64, end: bool) -> f64 {
    let (Some((y, m, d)), Some(k)) = (ymd(start), whole(months)) else {
        return f64::NAN;
    };
    let (first, next) = (month_start(y, m + k), month_start(y, m + k + 1));
    serial(if end {
        next - 1
    } else {
        first + d.min(next - first) - 1
    })
}

/// Day of the week of a serial, 0 = Sunday (serial 1, 1900-01-01, is a Sunday to Excel).
fn day_of_week(s: i64) -> i64 {
    (s + 6) % 7
}

/// WEEKDAY(serial, type): type 1 Sunday = 1 … Saturday = 7, 2 Monday = 1 … Sunday = 7,
/// 3 Monday = 0 … Sunday = 6, 11–17 Monday … Sunday = 1 (17 the same as 1); others NaN.
fn weekday(s: f64, kind: f64) -> f64 {
    let Some((_, _, _)) = ymd(s) else {
        return f64::NAN;
    };
    let d = day_of_week(s.trunc() as i64);
    let first = match kind.trunc() as i64 {
        1 | 17 => 0,
        2 | 11 => 1,
        3 => return ((d + 6) % 7) as f64,
        k @ 12..=16 => k - 10,
        _ => return f64::NAN,
    };
    ((d - first).rem_euclid(7) + 1) as f64
}

/// NETWORKDAYS(start, end, holidays): Monday–Friday days from start to end inclusive, less the
/// holidays among them (each once); negative when end is before start.
fn networkdays(a: f64, b: f64, holidays: impl Iterator<Item = f64>) -> f64 {
    if ymd(a).is_none() || ymd(b).is_none() {
        return f64::NAN;
    }
    let (a, b) = (a.trunc() as i64, b.trunc() as i64);
    let (lo, hi) = (a.min(b), a.max(b));
    let working = |s: i64| (1..=5).contains(&day_of_week(s));
    // Working days among serials 0..=s.
    let upto = |s: i64| {
        let n = s + 1;
        n / 7 * 5 + (0..n % 7).filter(|&i| working(i)).count() as i64
    };
    let mut off = Vec::new();
    for h in holidays {
        if h.is_nan() {
            return f64::NAN;
        }
        let h = h.trunc() as i64;
        if (lo..=hi).contains(&h) && working(h) && !off.contains(&h) {
            off.push(h);
        }
    }
    let n = upto(hi) - if lo > 0 { upto(lo - 1) } else { 0 } - off.len() as i64;
    (if a > b { -n } else { n }) as f64
}

/// The comparison of a conditional aggregate's criterion (`SUMIFS(…, range, ">=5")`). Compiled,
/// a criterion is two arguments: [`Criterion::code`], then the value it compares with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Criterion {
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
}

impl Criterion {
    const ALL: [Criterion; 6] = [
        Criterion::Eq,
        Criterion::Ne,
        Criterion::Lt,
        Criterion::Le,
        Criterion::Gt,
        Criterion::Ge,
    ];
    /// Added to the code when the value reaches the criterion through text (`">=" & x`):
    /// Excel writes the number with 15 significant digits, see [`round15`].
    const ROUNDED: u8 = 8;

    /// Splits a leading `<=`, `>=`, `<>`, `<`, `>` or `=` off a criterion text (none: `Eq`).
    pub fn split(text: &str) -> (Criterion, &str) {
        for (op, c) in [
            ("<=", Criterion::Le),
            (">=", Criterion::Ge),
            ("<>", Criterion::Ne),
            ("<", Criterion::Lt),
            (">", Criterion::Gt),
            ("=", Criterion::Eq),
        ] {
            if let Some(rest) = text.strip_prefix(op) {
                return (c, rest);
            }
        }
        (Criterion::Eq, text)
    }

    pub fn symbol(self) -> &'static str {
        match self {
            Criterion::Eq => "=",
            Criterion::Ne => "<>",
            Criterion::Lt => "<",
            Criterion::Le => "<=",
            Criterion::Gt => ">",
            Criterion::Ge => ">=",
        }
    }

    pub fn code(self, rounded: bool) -> f64 {
        let op = Criterion::ALL.iter().position(|&c| c == self).unwrap_or(0) as u8;
        f64::from(op + if rounded { Criterion::ROUNDED } else { 0 })
    }

    /// (comparison, rounded) of a [`Criterion::code`].
    pub fn from_code(code: f64) -> (Criterion, bool) {
        let c = code as u8;
        (
            Criterion::ALL[usize::from(c % Criterion::ROUNDED).min(5)],
            c >= Criterion::ROUNDED,
        )
    }

    /// Whether a range value `v` satisfies `<self> x`, comparing numbers as LibreOffice does
    /// ([`approx_eq`]). A NaN `v` (a blank, text or error cell) equals nothing, so it satisfies
    /// only `<>`.
    pub fn matches(self, v: f64, x: f64) -> bool {
        if v.is_nan() {
            return self == Criterion::Ne;
        }
        let eq = approx_eq(v, x);
        match self {
            Criterion::Eq => eq,
            Criterion::Ne => !eq,
            Criterion::Lt => v < x && !eq,
            Criterion::Le => v < x || eq,
            Criterion::Gt => v > x && !eq,
            Criterion::Ge => v > x || eq,
        }
    }
}

/// A criterion text's number: digits with an optional sign, decimal point and exponent, spaces
/// around (`"5"`, `"-0.25"`, `"1e3"`). Text Excel would also read as a number (`"5%"`, `"$5"`,
/// dates) is not accepted.
pub fn plain_number(text: &str) -> Option<f64> {
    let t = text.trim_matches(' ');
    let body = t.strip_prefix(['+', '-']).unwrap_or(t);
    let (mantissa, exponent) = match body.find(['e', 'E']) {
        Some(i) => (&body[..i], Some(&body[i + 1..])),
        None => (body, None),
    };
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    let mantissa_ok = match mantissa.split_once('.') {
        Some((a, b)) => {
            (digits(a) || a.is_empty())
                && (digits(b) || b.is_empty())
                && !(a.is_empty() && b.is_empty())
        }
        None => digits(mantissa),
    };
    let exponent_ok = exponent.is_none_or(|e| digits(e.strip_prefix(['+', '-']).unwrap_or(e)));
    if mantissa_ok && exponent_ok {
        t.parse().ok()
    } else {
        None
    }
}

/// LibreOffice's `rtl::math::approxEqual`: equal, or within a relative 2⁻⁴⁸ of each other
/// (but two different integers below 2⁵³ are never equal).
pub fn approx_eq(a: f64, b: f64) -> bool {
    const E48: f64 = 1.0 / (16_777_216.0 * 16_777_216.0);
    if a == b {
        return true;
    }
    if a == 0.0 || b == 0.0 {
        return false;
    }
    let d = (a - b).abs();
    if !d.is_finite() {
        return false;
    }
    let (a, b) = (a.abs(), b.abs());
    if d > a * E48 || d > b * E48 {
        return false;
    }
    let integer = |x: f64| x.fract() == 0.0 && x < 9_007_199_254_740_992.0;
    !(integer(d) && integer(a) && integer(b))
}

/// `x` written with 15 significant digits and read back, as Excel turns a number into text
/// (`">=" & x`).
pub fn round15(x: f64) -> f64 {
    if x.is_finite() {
        format!("{x:.14e}").parse().unwrap_or(x)
    } else {
        x
    }
}

/// The result of a conditional aggregate from its selected values: SUMIF(S), COUNTIF(S),
/// AVERAGEIFS (NaN when nothing is selected, Excel's #DIV/0!), MINIFS/MAXIFS (0 when nothing is
/// selected, as Excel). A NaN value propagates.
pub fn conditional(f: Func, selected: impl Iterator<Item = f64>) -> f64 {
    let (mut sum, mut n, mut lo, mut hi) = (0.0, 0usize, f64::INFINITY, f64::NEG_INFINITY);
    for v in selected {
        if v.is_nan() && f != Func::Countif && f != Func::Countifs {
            return f64::NAN;
        }
        sum += v;
        n += 1;
        lo = lo.min(v);
        hi = hi.max(v);
    }
    match f {
        Func::Countif | Func::Countifs => n as f64,
        Func::Averageifs if n == 0 => f64::NAN,
        Func::Averageifs => sum / n as f64,
        Func::Minifs if n == 0 => 0.0,
        Func::Minifs => lo,
        Func::Maxifs if n == 0 => 0.0,
        Func::Maxifs => hi,
        _ => sum,
    }
}

/// Standard normal CDF by Cody's rational approximations (ACM TOMS 715, as in R's `pnorm`),
/// relative error near machine precision down to the underflow at z ≈ −37.5.
#[allow(clippy::excessive_precision)] // published coefficients, kept verbatim
fn normal_cdf(x: f64) -> f64 {
    const A: [f64; 5] = [
        2.2352520354606839287,
        161.02823106855587881,
        1067.6894854603709582,
        18154.981253343561249,
        0.065682337918207449113,
    ];
    const B: [f64; 4] = [
        47.20258190468824187,
        976.09855173777669322,
        10260.932208618978205,
        45507.789335026729956,
    ];
    const C: [f64; 9] = [
        0.39894151208813466764,
        8.8831497943883759412,
        93.506656132177855979,
        597.27027639480026226,
        2494.5375852903726711,
        6848.1904505362823326,
        11602.651437647350124,
        9842.7148383839780218,
        1.0765576773720192317e-8,
    ];
    const D: [f64; 8] = [
        22.266688044328115691,
        235.38790178262499861,
        1519.377599407554805,
        6485.558298266760755,
        18615.571640885098091,
        34900.952721145977266,
        38912.003286093271411,
        19685.429676859990727,
    ];
    const P: [f64; 6] = [
        0.21589853405795699,
        0.1274011611602473639,
        0.022235277870649807,
        0.001421619193227893466,
        2.9112874951168792e-5,
        0.02307344176494017303,
    ];
    const Q: [f64; 5] = [
        1.28426009614491121,
        0.468238212480865118,
        0.0659881378689285515,
        0.00378239633202758244,
        7.29751555083966205e-5,
    ];
    if x.is_nan() {
        return f64::NAN;
    }
    let y = x.abs();
    if y <= 0.67448975 {
        let (mut num, mut den) = (0.0, 0.0);
        if y > f64::EPSILON * 0.5 {
            let xsq = x * x;
            num = A[4] * xsq;
            den = xsq;
            for i in 0..3 {
                num = (num + A[i]) * xsq;
                den = (den + B[i]) * xsq;
            }
        }
        return 0.5 + x * (num + A[3]) / (den + B[3]);
    }
    let r = if y <= 32f64.sqrt() {
        let (mut num, mut den) = (C[8] * y, y);
        for i in 0..7 {
            num = (num + C[i]) * y;
            den = (den + D[i]) * y;
        }
        (num + C[7]) / (den + D[7])
    } else {
        let xsq = 1.0 / (x * x);
        let (mut num, mut den) = (P[5] * xsq, xsq);
        for i in 0..4 {
            num = (num + P[i]) * xsq;
            den = (den + Q[i]) * xsq;
        }
        let r = xsq * (num + P[4]) / (den + Q[4]);
        (1.0 / (2.0 * std::f64::consts::PI).sqrt() - r) / y
    };
    // exp(-y²/2) split as exp(-s²/2)·exp(-(y-s)(y+s)/2) with s = y rounded down to 1/16.
    let s = (y * 16.0).trunc() / 16.0;
    let tail = (-s * s * 0.5).exp() * (-(y - s) * (y + s) * 0.5).exp() * r;
    if x > 0.0 { 1.0 - tail } else { tail }
}

/// Standard deviation with `ddof` = 1 (sample) or 0 (population); NaN with too few values.
fn std_dev(values: impl Iterator<Item = f64> + Clone, ddof: f64) -> f64 {
    let (s, n) = values
        .clone()
        .fold((0.0, 0.0), |(s, n), v| (s + v, n + 1.0));
    if n - ddof <= 0.0 {
        return f64::NAN;
    }
    let mean = s / n;
    (values.map(|v| (v - mean).powi(2)).sum::<f64>() / (n - ddof)).sqrt()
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_serial_round_trips_through_its_date() {
        let mut days_in_month = 0;
        for s in 0..=MAX_SERIAL {
            let (y, m, d) = ymd(s as f64).unwrap();
            assert_eq!(
                date(y as f64, m as f64, d as f64),
                s as f64,
                "{s}: {y}-{m}-{d}"
            );
            // Consecutive serials are consecutive days of Excel's calendar.
            if s > 1 {
                let (_, pm, pd) = ymd((s - 1) as f64).unwrap();
                assert!(d == pd + 1 || (d == 1 && m != pm), "{s}");
            }
            if d == 1 {
                days_in_month = 0;
            }
            days_in_month += 1;
            assert!(days_in_month <= 31);
        }
        assert_eq!(ymd(60.0), Some((1900, 2, 29)));
        assert_eq!(ymd(MAX_SERIAL as f64 + 0.5), Some((9999, 12, 31)));
        assert_eq!(ymd(MAX_SERIAL as f64 + 1.0), None);
        assert_eq!(ymd(-0.5), None);
    }
}
