//! # eightball-data
//!
//! Import tabular data (CSV/TSV, Excel/ODS, JSON records) into a simple column table, and
//! extract time series with inferred frequency. See ADR-0009.

use std::path::Path;

use calamine::{Data, Reader, Sheets, open_workbook_auto, open_workbook_auto_from_rs};
use serde::Serialize;

mod align;
mod prepare;
pub use align::{Aggregation, as_of, resample};
pub use prepare::{StepRows, prepare};

#[derive(Debug, thiserror::Error)]
pub enum DataError {
    #[error("cannot read {path}: {message}")]
    Read { path: String, message: String },
    #[error("unsupported file type '{0}' (supported: csv, tsv, txt, xlsx, xls, xlsm, ods, json)")]
    Unsupported(String),
    #[error("no sheet named '{0}'")]
    NoSheet(String),
    #[error("no column named '{name}' (have: {have})")]
    NoColumn { name: String, have: String },
    #[error("{0}")]
    Invalid(String),
}

/// One cell. Dates from spreadsheets become ISO `YYYY-MM-DD` text.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(untagged)]
pub enum Cell {
    Number(f64),
    Text(String),
    Empty,
}

impl Cell {
    /// Numeric value, parsing text like `1,234.5`, `$12`, `45%` and `(3)` (accounting negative).
    pub fn number(&self) -> Option<f64> {
        match self {
            Cell::Number(v) => Some(*v),
            Cell::Text(t) => parse_number(t),
            Cell::Empty => None,
        }
    }

    pub fn text(&self) -> String {
        match self {
            Cell::Number(v) => {
                if v.fract() == 0.0 && v.abs() < 1e15 {
                    format!("{}", *v as i64)
                } else {
                    v.to_string()
                }
            }
            Cell::Text(t) => t.clone(),
            Cell::Empty => String::new(),
        }
    }
}

pub fn parse_number(s: &str) -> Option<f64> {
    let t = s.trim();
    if t.is_empty() {
        return None;
    }
    let (neg, t) = match t.strip_prefix('(').and_then(|x| x.strip_suffix(')')) {
        Some(inner) => (true, inner),
        None => (false, t),
    };
    let pct = t.ends_with('%');
    let cleaned: String = t
        .chars()
        .filter(|c| !matches!(c, ',' | '$' | '€' | '£' | '%' | ' ' | '_'))
        .collect();
    let v: f64 = cleaned.parse().ok()?;
    let v = if pct { v / 100.0 } else { v };
    Some(if neg { -v } else { v })
}

#[derive(Debug, Clone, Serialize)]
pub struct Column {
    pub name: String,
    pub cells: Vec<Cell>,
}

impl Column {
    pub fn numbers(&self) -> Vec<Option<f64>> {
        self.cells.iter().map(Cell::number).collect()
    }

    /// Share of non-empty cells that are numeric.
    pub fn numeric_share(&self) -> f64 {
        let filled: Vec<&Cell> = self.cells.iter().filter(|c| **c != Cell::Empty).collect();
        if filled.is_empty() {
            return 0.0;
        }
        filled.iter().filter(|c| c.number().is_some()).count() as f64 / filled.len() as f64
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct Table {
    pub columns: Vec<Column>,
}

impl Table {
    pub fn rows(&self) -> usize {
        self.columns.first().map_or(0, |c| c.cells.len())
    }

    pub fn column(&self, name: &str) -> Result<&Column, DataError> {
        self.columns
            .iter()
            .find(|c| c.name == name)
            .ok_or_else(|| DataError::NoColumn {
                name: name.into(),
                have: self
                    .columns
                    .iter()
                    .map(|c| c.name.as_str())
                    .collect::<Vec<_>>()
                    .join(", "),
            })
    }

    /// CSV text (numbers as [`Cell::text`]). Text that a spreadsheet would run as a formula
    /// (`=`, `+`, `-`, `@` first, and not a number) is refused.
    pub fn to_csv(&self) -> Result<String, DataError> {
        let mut w = csv::Writer::from_writer(vec![]);
        let fail = |e: csv::Error| DataError::Invalid(e.to_string());
        w.write_record(self.columns.iter().map(|c| c.name.as_str()))
            .map_err(fail)?;
        for r in 0..self.rows() {
            let row: Vec<String> = self.columns.iter().map(|c| c.cells[r].text()).collect();
            if let Some(v) = row.iter().find(|v| {
                v.trim_start().starts_with(['=', '+', '-', '@'])
                    && !v.parse::<f64>().is_ok_and(f64::is_finite)
            }) {
                return Err(DataError::Invalid(format!(
                    "row {}: {v:?} begins with a spreadsheet formula marker; not written",
                    r + 1
                )));
            }
            w.write_record(&row).map_err(fail)?;
        }
        String::from_utf8(
            w.into_inner()
                .map_err(|e| DataError::Invalid(e.to_string()))?,
        )
        .map_err(|e| DataError::Invalid(e.to_string()))
    }

    fn from_rows(header: Vec<String>, rows: Vec<Vec<Cell>>) -> Table {
        let width = header
            .len()
            .max(rows.iter().map(Vec::len).max().unwrap_or(0));
        let mut columns: Vec<Column> = (0..width)
            .map(|i| Column {
                name: header
                    .get(i)
                    .filter(|h| !h.trim().is_empty())
                    .cloned()
                    .unwrap_or_else(|| format!("column_{}", i + 1)),
                cells: Vec::with_capacity(rows.len()),
            })
            .collect();
        for r in rows {
            if r.iter().all(|c| *c == Cell::Empty) {
                continue;
            }
            for (i, col) in columns.iter_mut().enumerate() {
                col.cells.push(r.get(i).cloned().unwrap_or(Cell::Empty));
            }
        }
        Table { columns }
    }
}

fn read_err(path: &Path, e: impl std::fmt::Display) -> DataError {
    DataError::Read {
        path: path.display().to_string(),
        message: e.to_string(),
    }
}

// Keep integer identifiers exact; numeric consumers can still parse the text as f64.
fn integer_cell(v: i128) -> Cell {
    if v.unsigned_abs() > (1_u128 << 53) {
        Cell::Text(v.to_string())
    } else {
        Cell::Number(v as f64)
    }
}

fn text_cell(s: &str) -> Cell {
    let t = s.trim();
    if t.is_empty() {
        Cell::Empty
    } else {
        Cell::Text(t.to_string())
    }
}

/// Load a table. `sheet` selects a worksheet (spreadsheets) or a table / `SELECT` query
/// (SQLite); default: the first. Encrypted files (`sales.csv.age`) are decrypted in memory.
pub fn load(path: &Path, sheet: Option<&str>) -> Result<Table, DataError> {
    let encrypted = eightball_crypt::is_encrypted(path);
    let ext = (if encrypted {
        path.with_extension("")
    } else {
        path.to_path_buf()
    })
    .extension()
    .and_then(|e| e.to_str())
    .unwrap_or_default()
    .to_ascii_lowercase();
    match ext.as_str() {
        "csv" | "tsv" | "txt" => {
            load_delimited(path, if ext == "csv" { None } else { Some(b'\t') })
        }
        "xlsx" | "xlsm" | "xls" | "xlsb" | "ods" if encrypted => {
            let bytes = std::io::Cursor::new(read(path)?);
            read_workbook(path, open_workbook_auto_from_rs(bytes), sheet)
        }
        "xlsx" | "xlsm" | "xls" | "xlsb" | "ods" => {
            read_workbook(path, open_workbook_auto(path), sheet)
        }
        "json" => load_json(path),
        "parquet" | "pq" if encrypted => read_parquet(path, bytes::Bytes::from(read(path)?)),
        "parquet" | "pq" => read_parquet(
            path,
            std::fs::File::open(path).map_err(|e| read_err(path, e))?,
        ),
        // SQLite can only open a file on disk, and plaintext must never be written there.
        "sqlite" | "sqlite3" | "db" if encrypted => Err(DataError::Invalid(format!(
            "{}: encrypted SQLite databases cannot be opened in memory; decrypt it with `8ball decrypt` first",
            path.display()
        ))),
        "sqlite" | "sqlite3" | "db" => load_sqlite(path, sheet),
        other => Err(DataError::Unsupported(other.to_string())),
    }
}

/// File bytes, decrypted in memory when the file is encrypted.
fn read(path: &Path) -> Result<Vec<u8>, DataError> {
    eightball_crypt::read(path).map_err(|e| read_err(path, e))
}

fn load_delimited(path: &Path, delimiter: Option<u8>) -> Result<Table, DataError> {
    let bytes = read(path)?;
    let text = String::from_utf8_lossy(&bytes);
    let text = text.strip_prefix('\u{feff}').unwrap_or(&text);
    // Sniff the delimiter from the first line when not given: , ; or tab.
    let delim = delimiter.unwrap_or_else(|| {
        let first = text.lines().next().unwrap_or_default();
        (*b",;\t")
            .into_iter()
            .max_by_key(|d| first.matches(*d as char).count())
            .unwrap_or(b',')
    });
    let mut rdr = csv::ReaderBuilder::new()
        .delimiter(delim)
        .flexible(true)
        .has_headers(true)
        .from_reader(text.as_bytes());
    let header: Vec<String> = rdr
        .headers()
        .map_err(|e| read_err(path, e))?
        .iter()
        .map(|h| h.trim().to_string())
        .collect();
    let mut rows = Vec::new();
    for rec in rdr.records() {
        let rec = rec.map_err(|e| read_err(path, e))?;
        rows.push(rec.iter().map(text_cell).collect());
    }
    Ok(Table::from_rows(header, rows))
}

/// Excel serial day → ISO date (1900 date system; serial 25569 = 1970-01-01).
pub fn excel_serial_to_iso(serial: f64) -> String {
    let days = serial.floor() as i64 - 25_569;
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}")
}

fn read_workbook<RS: std::io::Read + std::io::Seek>(
    path: &Path,
    wb: Result<Sheets<RS>, calamine::Error>,
    sheet: Option<&str>,
) -> Result<Table, DataError> {
    let mut wb = wb.map_err(|e| read_err(path, e))?;
    let names = wb.sheet_names();
    let name = match sheet {
        Some(s) => names
            .iter()
            .find(|n| n.as_str() == s)
            .cloned()
            .ok_or_else(|| DataError::NoSheet(s.into()))?,
        None => names
            .first()
            .cloned()
            .ok_or_else(|| DataError::Invalid("workbook has no sheets".into()))?,
    };
    let range = wb.worksheet_range(&name).map_err(|e| read_err(path, e))?;
    let mut rows = range.rows().map(|r| {
        r.iter()
            .map(|c| match c {
                Data::Int(i) => integer_cell(i128::from(*i)),
                Data::Float(f) => Cell::Number(*f),
                Data::Bool(b) => Cell::Number(f64::from(u8::from(*b))),
                Data::String(s) => text_cell(s),
                Data::DateTime(dt) => Cell::Text(excel_serial_to_iso(dt.as_f64())),
                Data::DateTimeIso(s) | Data::DurationIso(s) => {
                    Cell::Text(s.chars().take(10).collect())
                }
                Data::Error(_) | Data::Empty => Cell::Empty,
            })
            .collect::<Vec<Cell>>()
    });
    let header = rows
        .next()
        .unwrap_or_default()
        .iter()
        .map(Cell::text)
        .collect();
    Ok(Table::from_rows(header, rows.collect()))
}

/// ISO text for a timestamp in milliseconds since 1970 (date only at midnight).
fn iso_from_millis(ms: i64) -> String {
    let days = ms.div_euclid(86_400_000);
    let rem = ms.rem_euclid(86_400_000) / 1000;
    let date = excel_serial_to_iso((days + 25_569) as f64);
    if rem == 0 {
        date
    } else {
        format!(
            "{date}T{:02}:{:02}:{:02}",
            rem / 3600,
            rem / 60 % 60,
            rem % 60
        )
    }
}

fn read_parquet<R: parquet::file::reader::ChunkReader + 'static>(
    path: &Path,
    file: R,
) -> Result<Table, DataError> {
    use parquet::file::reader::{FileReader, SerializedFileReader};
    use parquet::record::Field;
    let reader = SerializedFileReader::new(file).map_err(|e| read_err(path, e))?;
    let header: Vec<String> = reader
        .metadata()
        .file_metadata()
        .schema_descr()
        .root_schema()
        .get_fields()
        .iter()
        .map(|f| f.name().to_string())
        .collect();
    let mut rows = Vec::new();
    for row in reader.get_row_iter(None).map_err(|e| read_err(path, e))? {
        let row = row.map_err(|e| read_err(path, e))?;
        let mut cells = vec![Cell::Empty; header.len()];
        for (name, field) in row.get_column_iter() {
            let Some(i) = header.iter().position(|h| h == name) else {
                continue;
            };
            cells[i] = match field {
                Field::Null => Cell::Empty,
                Field::Bool(b) => Cell::Number(f64::from(u8::from(*b))),
                Field::Byte(v) => Cell::Number(f64::from(*v)),
                Field::Short(v) => Cell::Number(f64::from(*v)),
                Field::Int(v) => Cell::Number(f64::from(*v)),
                Field::Long(v) => integer_cell(i128::from(*v)),
                Field::UByte(v) => Cell::Number(f64::from(*v)),
                Field::UShort(v) => Cell::Number(f64::from(*v)),
                Field::UInt(v) => Cell::Number(f64::from(*v)),
                Field::ULong(v) => integer_cell(i128::from(*v)),
                Field::Float(v) => Cell::Number(f64::from(*v)),
                Field::Double(v) => Cell::Number(*v),
                Field::Float16(v) => Cell::Number(f64::from(*v)),
                Field::Str(t) => text_cell(t),
                Field::Date(d) => Cell::Text(excel_serial_to_iso(f64::from(*d) + 25_569.0)),
                Field::TimestampMillis(ms) => Cell::Text(iso_from_millis(*ms)),
                Field::TimestampMicros(us) => Cell::Text(iso_from_millis(us.div_euclid(1000))),
                other => text_cell(&other.to_string()),
            };
        }
        rows.push(cells);
    }
    Ok(Table::from_rows(header, rows))
}

fn load_sqlite(path: &Path, table: Option<&str>) -> Result<Table, DataError> {
    use rusqlite::{Connection, OpenFlags, types::ValueRef};
    let conn = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)
        .map_err(|e| read_err(path, e))?;
    let sql = match table.map(str::trim) {
        Some(q)
            if q.len() > 6
                && (q[..6].eq_ignore_ascii_case("select")
                    || q[..4].eq_ignore_ascii_case("with")) =>
        {
            q.to_string()
        }
        Some(t) => format!("SELECT * FROM \"{}\"", t.replace('"', "\"\"")),
        None => {
            let first: String = conn
                .query_row(
                    "SELECT name FROM sqlite_master WHERE type IN ('table','view') AND name NOT LIKE 'sqlite_%' ORDER BY rowid LIMIT 1",
                    [],
                    |r| r.get(0),
                )
                .map_err(|_| DataError::Invalid(format!("{} has no tables", path.display())))?;
            format!("SELECT * FROM \"{}\"", first.replace('"', "\"\""))
        }
    };
    let mut stmt = conn.prepare(&sql).map_err(|e| read_err(path, e))?;
    if !stmt.readonly() {
        return Err(DataError::Invalid(
            "only read-only queries are allowed".into(),
        ));
    }
    let header: Vec<String> = stmt.column_names().map(str::to_string).collect();
    let n = header.len();
    let mut rows = Vec::new();
    let mut q = stmt.query([]).map_err(|e| read_err(path, e))?;
    while let Some(r) = q.next().map_err(|e| read_err(path, e))? {
        rows.push(
            (0..n)
                .map(|i| match r.get_ref(i) {
                    Ok(ValueRef::Integer(v)) => integer_cell(i128::from(v)),
                    Ok(ValueRef::Real(v)) => Cell::Number(v),
                    Ok(ValueRef::Text(t)) => text_cell(&String::from_utf8_lossy(t)),
                    _ => Cell::Empty,
                })
                .collect(),
        );
    }
    Ok(Table::from_rows(header, rows))
}

fn load_json(path: &Path) -> Result<Table, DataError> {
    let v: serde_json::Value =
        serde_json::from_slice(&read(path)?).map_err(|e| read_err(path, e))?;
    // Accept [ {..}, {..} ] or { "data": [ ... ] }.
    let records = v
        .as_array()
        .or_else(|| v.get("data").and_then(|d| d.as_array()))
        .ok_or_else(|| {
            DataError::Invalid("JSON must be an array of records (or {\"data\": [...]})".into())
        })?;
    let mut header: Vec<String> = Vec::new();
    for r in records {
        if let Some(o) = r.as_object() {
            for k in o.keys() {
                if !header.contains(k) {
                    header.push(k.clone());
                }
            }
        }
    }
    let rows = records
        .iter()
        .map(|r| {
            header
                .iter()
                .map(|k| match r.get(k) {
                    Some(serde_json::Value::Number(n)) => n
                        .as_i64()
                        .map(i128::from)
                        .or_else(|| n.as_u64().map(i128::from))
                        .map_or_else(
                            || n.as_f64().map_or(Cell::Empty, Cell::Number),
                            integer_cell,
                        ),
                    Some(serde_json::Value::String(s)) => text_cell(s),
                    Some(serde_json::Value::Bool(b)) => Cell::Number(f64::from(u8::from(*b))),
                    _ => Cell::Empty,
                })
                .collect()
        })
        .collect();
    Ok(Table::from_rows(header, rows))
}

/// Time unit of a series, inferred from its labels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Frequency {
    Daily,
    Weekly,
    Monthly,
    Quarterly,
    Yearly,
    Periods,
}

impl Frequency {
    /// Natural seasonal cycle length.
    pub fn season(self) -> Option<usize> {
        match self {
            Frequency::Daily => Some(7),
            Frequency::Weekly => Some(52),
            Frequency::Monthly => Some(12),
            Frequency::Quarterly => Some(4),
            Frequency::Yearly | Frequency::Periods => None,
        }
    }
}

/// Days since 1970-01-01 for an ISO-like date `YYYY-MM-DD` (also `YYYY/MM/DD`, `YYYY-MM`).
pub fn parse_date(s: &str) -> Option<i64> {
    let parts: Vec<&str> = s
        .trim()
        .get(..10.min(s.trim().len()))?
        .split(['-', '/'])
        .collect();
    let y: i64 = parts.first()?.parse().ok()?;
    let m: i64 = parts.get(1)?.parse().ok()?;
    let d: i64 = parts.get(2).map_or(Some(1), |d| d.parse().ok())?;
    if !(1000..=9999).contains(&y) || !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return None;
    }
    let max_day = match m {
        2 => {
            if y % 4 == 0 && (y % 100 != 0 || y % 400 == 0) {
                29
            } else {
                28
            }
        }
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    };
    if d > max_day {
        return None;
    }
    let (y2, m2) = if m <= 2 { (y - 1, m + 9) } else { (y, m - 3) };
    let era = y2.div_euclid(400);
    let yoe = y2 - era * 400;
    let doy = (153 * m2 + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    Some(era * 146_097 + doe - 719_468)
}

pub fn infer_frequency(labels: &[String]) -> Frequency {
    let days: Vec<i64> = labels.iter().filter_map(|l| parse_date(l)).collect();
    if days.len() < 3 || days.len() != labels.len() {
        return Frequency::Periods;
    }
    let mut gaps: Vec<i64> = days.windows(2).map(|w| w[1] - w[0]).collect();
    gaps.sort_unstable();
    match gaps[gaps.len() / 2] {
        1 => Frequency::Daily,
        7 => Frequency::Weekly,
        28..=31 => Frequency::Monthly,
        89..=92 => Frequency::Quarterly,
        365 | 366 => Frequency::Yearly,
        _ => Frequency::Periods,
    }
}

/// Labels for `h` periods after the last label.
pub fn future_labels(labels: &[String], freq: Frequency, h: usize) -> Vec<String> {
    let last = labels.last().and_then(|l| parse_date(l));
    let iso = |days: i64| excel_serial_to_iso((days + 25_569) as f64);
    let add_months = |days: i64, k: i64| {
        let s = iso(days);
        let (y, m): (i64, i64) = (s[..4].parse().unwrap_or(1970), s[5..7].parse().unwrap_or(1));
        let total = y * 12 + (m - 1) + k;
        let day: i64 = s[8..10].parse().unwrap_or(1);
        let (ny, nm) = (total.div_euclid(12), total.rem_euclid(12) + 1);
        let max_day = [
            31,
            if ny % 4 == 0 && (ny % 100 != 0 || ny % 400 == 0) {
                29
            } else {
                28
            },
            31,
            30,
            31,
            30,
            31,
            31,
            30,
            31,
            30,
            31,
        ][(nm - 1) as usize];
        format!("{ny:04}-{nm:02}-{:02}", day.min(max_day))
    };
    let numeric_step = numeric_step(labels);
    (1..=h as i64)
        .map(|k| match (last, freq) {
            (Some(d), Frequency::Daily) => iso(d + k),
            (Some(d), Frequency::Weekly) => iso(d + 7 * k),
            (Some(d), Frequency::Monthly) => add_months(d, k),
            (Some(d), Frequency::Quarterly) => add_months(d, 3 * k),
            (Some(d), Frequency::Yearly) => add_months(d, 12 * k),
            _ => {
                // Preserve numeric time cadence, including fractional Unix seconds.
                match labels.last().and_then(|l| l.trim().parse::<f64>().ok()) {
                    Some(v) if v.is_finite() => {
                        format!("{}", v + numeric_step.unwrap_or(1.0) * k as f64)
                    }
                    _ => format!("+{k}"),
                }
            }
        })
        .collect()
}

/// 0-based period of a label (a history label, or a future one up to 1,000 periods out).
/// Matches the exact text first, then by date ("2024-11" matches "2024-11-01" for monthly
/// data: the label whose period contains the date).
pub fn period_index(labels: &[String], freq: Frequency, label: &str) -> Option<usize> {
    let label = label.trim();
    if let Some(i) = labels.iter().position(|l| l == label) {
        return Some(i);
    }
    let future = future_labels(labels, freq, 1000);
    if let Some(i) = future.iter().position(|l| l == label) {
        return Some(labels.len() + i);
    }
    let target = parse_date(label).or_else(|| parse_date(&format!("{label}-01")))?;
    // The last period starting on or before the date, if the date falls within its span.
    let all: Vec<i64> = labels
        .iter()
        .chain(&future)
        .filter_map(|l| parse_date(l))
        .collect();
    if all.len() != labels.len() + future.len() {
        return None;
    }
    let i = all.iter().rposition(|&d| d <= target)?;
    let span = match freq {
        Frequency::Daily => 1,
        Frequency::Weekly => 7,
        Frequency::Monthly => 31,
        Frequency::Quarterly => 92,
        Frequency::Yearly => 366,
        Frequency::Periods => 1,
    };
    let next = all.get(i + 1).copied().unwrap_or(all[i] + span);
    (target < next).then_some(i)
}

#[derive(Debug, Clone, Serialize)]
pub struct Series {
    pub name: String,
    /// Time column used for the labels (`None` = row numbers).
    pub time: Option<String>,
    pub labels: Vec<String>,
    /// `None` for missing values.
    pub values: Vec<Option<f64>>,
    pub frequency: Frequency,
}

/// Extract a series. `value` defaults to the first mostly-numeric column that is not the time
/// column; `time` defaults to the first column whose values look like dates.
pub fn series(table: &Table, time: Option<&str>, value: Option<&str>) -> Result<Series, DataError> {
    let time_col = match time {
        Some(t) => Some(table.column(t)?),
        None => table.columns.iter().find(|c| {
            c.cells
                .iter()
                .filter(|x| **x != Cell::Empty)
                .all(|x| parse_date(&x.text()).is_some())
        }),
    };
    let value_col = match value {
        Some(v) => table.column(v)?,
        None => table
            .columns
            .iter()
            .find(|c| {
                Some(c.name.as_str()) != time_col.map(|t| t.name.as_str())
                    && c.numeric_share() > 0.9
            })
            .ok_or_else(|| DataError::Invalid("no numeric column found".into()))?,
    };
    let labels: Vec<String> = match time_col {
        Some(t) => t.cells.iter().map(Cell::text).collect(),
        None => (1..=table.rows()).map(|i| i.to_string()).collect(),
    };
    let frequency = infer_frequency(&labels);
    Ok(Series {
        name: value_col.name.clone(),
        time: time_col.map(|t| t.name.clone()),
        labels,
        values: value_col.numbers(),
        frequency,
    })
}

/// Split a long-format table (one row per series and period) into one series per `id` value,
/// in first-seen order. Rows are ordered by date within each series when the time column has
/// dates or numeric timestamps; other labels keep file order. Explicit periods must be unique,
/// and date/numeric grids must be regular. `time`/`value` default as in [`series`], excluding id.
/// Key column → value for one series of `panel_by_keys`.
pub type KeyValues = std::collections::BTreeMap<String, String>;

/// Long-format panel whose series are identified by several key columns (e.g. region and
/// product). The series name is `key1=value1/key2=value2…`; the returned maps give each
/// series' key values. Key columns are removed before the value column is chosen.
pub fn panel_by_keys(
    table: &Table,
    keys: &[String],
    time: Option<&str>,
    value: Option<&str>,
) -> Result<(Vec<Series>, Vec<KeyValues>), DataError> {
    if keys.is_empty() {
        return Err(DataError::Invalid("give at least one key column".into()));
    }
    let cols: Vec<&Column> = keys
        .iter()
        .map(|k| table.column(k))
        .collect::<Result<_, _>>()?;
    const ID: &str = "\u{1}8ball_key";
    let mut cells = Vec::with_capacity(table.rows());
    for row in 0..table.rows() {
        let mut parts = Vec::with_capacity(keys.len());
        for (k, c) in keys.iter().zip(&cols) {
            let v = c.cells[row].text();
            if v.is_empty() {
                return Err(DataError::Invalid(format!(
                    "row {} has no value in key column '{k}'",
                    row + 1
                )));
            }
            if v.contains(['=', '/']) {
                return Err(DataError::Invalid(format!(
                    "key value {v:?} in column '{k}' contains '=' or '/'"
                )));
            }
            parts.push(format!("{k}={v}"));
        }
        cells.push(Cell::Text(parts.join("/")));
    }
    let mut columns: Vec<Column> = table
        .columns
        .iter()
        .filter(|c| !keys.contains(&c.name))
        .cloned()
        .collect();
    columns.push(Column {
        name: ID.into(),
        cells,
    });
    let series = panel(&Table { columns }, ID, time, value)?;
    let maps = series
        .iter()
        .map(|s| {
            s.name
                .split('/')
                .filter_map(|kv| {
                    kv.split_once('=')
                        .map(|(k, v)| (k.to_string(), v.to_string()))
                })
                .collect()
        })
        .collect();
    Ok((series, maps))
}

pub fn panel(
    table: &Table,
    id: &str,
    time: Option<&str>,
    value: Option<&str>,
) -> Result<Vec<Series>, DataError> {
    let ids = table.column(id)?;
    let rest = Table {
        columns: table
            .columns
            .iter()
            .filter(|c| c.name != id)
            .cloned()
            .collect(),
    };
    let all = series(&rest, time, value)?;
    let mut groups: Vec<(String, Vec<usize>)> = Vec::new();
    let mut index: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
    for (row, cell) in ids.cells.iter().enumerate() {
        let key = cell.text();
        if key.is_empty() {
            return Err(DataError::Invalid(format!(
                "row {} has no value in id column '{id}'",
                row + 1
            )));
        }
        let g = *index.entry(key.clone()).or_insert_with(|| {
            groups.push((key, vec![]));
            groups.len() - 1
        });
        groups[g].1.push(row);
    }
    groups
        .into_iter()
        .map(|(key, mut rows)| {
            let labels: Vec<String> = if all.time.is_some() {
                order_panel_rows(&key, &all.labels, &mut rows)?;
                rows.iter().map(|&r| all.labels[r].clone()).collect()
            } else {
                (1..=rows.len()).map(|i| i.to_string()).collect()
            };
            Ok(Series {
                name: key,
                time: all.time.clone(),
                frequency: infer_frequency(&labels),
                values: rows.iter().map(|&r| all.values[r]).collect(),
                labels,
            })
        })
        .collect()
}

/// Positive numeric cadence, or None for nonnumeric/irregular labels.
fn numeric_step(labels: &[String]) -> Option<f64> {
    let values: Vec<f64> = labels
        .iter()
        .map(|s| s.trim().parse::<f64>().ok())
        .collect::<Option<_>>()?;
    values.get(1)?;
    let step = (values.last()? - values[0]) / (values.len() - 1) as f64;
    // Fractional epoch seconds incur rounding at the timestamp's scale, not the step's.
    let tolerance =
        (4.0 * f64::EPSILON * values[0].abs().max(values.last()?.abs())).max(1e-9 * step.abs());
    (step.is_finite()
        && step > 0.0
        && values.iter().all(|v| v.is_finite())
        && values
            .windows(2)
            .all(|w| ((w[1] - w[0]) - step).abs() <= tolerance))
    .then_some(step)
}

fn order_panel_rows(id: &str, labels: &[String], rows: &mut [usize]) -> Result<(), DataError> {
    let invalid = |message: &str| DataError::Invalid(format!("series '{id}': {message}"));
    let mut seen = std::collections::HashSet::new();
    for &row in rows.iter() {
        let label = labels[row].trim();
        if label.is_empty() {
            return Err(invalid("time labels must not be empty"));
        }
        if !seen.insert(label) {
            return Err(invalid(&format!("more than one row for {label}")));
        }
    }
    let is_date = |s: &str| {
        s.get(..4).is_some_and(|y| y.parse::<u32>().is_ok())
            && s.as_bytes()
                .get(4)
                .is_some_and(|c| matches!(c, b'-' | b'/'))
    };
    if rows.iter().any(|&r| is_date(&labels[r])) {
        let dates: Option<Vec<i64>> = rows
            .iter()
            .map(|&r| {
                let label = &labels[r];
                if matches!(label.len(), 7 | 10) {
                    parse_date(label)
                } else {
                    None
                }
            })
            .collect();
        let dates = dates.ok_or_else(|| invalid("use valid date-only labels, or numeric Unix seconds for sub-day data; mixed time labels are unsupported"))?;
        let mut order: Vec<usize> = (0..rows.len()).collect();
        order.sort_by_key(|&k| dates[k]);
        let sorted: Vec<usize> = order.iter().map(|&k| rows[k]).collect();
        if let Some(w) = order.windows(2).find(|w| dates[w[0]] == dates[w[1]]) {
            return Err(invalid(&format!(
                "more than one row for {}",
                labels[rows[w[0]]]
            )));
        }
        rows.copy_from_slice(&sorted);
        if rows.len() >= 3 {
            let sorted_labels: Vec<String> = rows.iter().map(|&r| labels[r].clone()).collect();
            let frequency = infer_frequency(&sorted_labels);
            let months = |r: usize| -> i64 {
                let parts: Vec<_> = labels[r].split(['-', '/']).collect();
                parts[0].parse::<i64>().unwrap() * 12 + parts[1].parse::<i64>().unwrap()
            };
            let regular = match frequency {
                Frequency::Daily | Frequency::Weekly => {
                    let gap = if frequency == Frequency::Daily { 1 } else { 7 };
                    order.windows(2).all(|w| dates[w[1]] - dates[w[0]] == gap)
                }
                Frequency::Monthly | Frequency::Quarterly | Frequency::Yearly => {
                    let gap = match frequency {
                        Frequency::Monthly => 1,
                        Frequency::Quarterly => 3,
                        _ => 12,
                    };
                    rows.windows(2).all(|w| months(w[1]) - months(w[0]) == gap)
                }
                Frequency::Periods => false,
            };
            if !regular {
                return Err(invalid(
                    "irregular or unsupported calendar grid; resample to regular periods before forecasting",
                ));
            }
        }
    } else {
        let numeric: Option<Vec<f64>> = rows
            .iter()
            .map(|&r| labels[r].trim().parse::<f64>().ok())
            .collect();
        if let Some(values) = numeric {
            if values.iter().any(|v| !v.is_finite()) {
                return Err(invalid("numeric time labels must be finite"));
            }
            let mut order: Vec<usize> = (0..rows.len()).collect();
            order.sort_by(|&a, &b| values[a].total_cmp(&values[b]));
            if let Some(w) = order.windows(2).find(|w| values[w[0]] == values[w[1]]) {
                return Err(invalid(&format!(
                    "more than one row for {}",
                    labels[rows[w[0]]]
                )));
            }
            let sorted: Vec<usize> = order.iter().map(|&k| rows[k]).collect();
            rows.copy_from_slice(&sorted);
            let sorted_labels: Vec<String> = rows.iter().map(|&r| labels[r].clone()).collect();
            if rows.len() >= 2 && numeric_step(&sorted_labels).is_none() {
                return Err(invalid(
                    "irregular numeric time grid; resample before forecasting",
                ));
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod period_tests {
    use super::*;

    #[test]
    fn period_index_matches_labels_dates_and_future_periods() {
        let labels: Vec<String> = (1..=24)
            .map(|i| format!("{}-{:02}-01", 2020 + (i - 1) / 12, (i - 1) % 12 + 1))
            .collect();
        let f = Frequency::Monthly;
        assert_eq!(period_index(&labels, f, "2020-01-01"), Some(0));
        assert_eq!(period_index(&labels, f, "2021-03"), Some(14));
        assert_eq!(period_index(&labels, f, "2021-03-17"), Some(14));
        assert_eq!(period_index(&labels, f, "2022-02-01"), Some(25));
        assert_eq!(period_index(&labels, f, "2019-12"), None);
        assert_eq!(period_index(&labels, f, "soon"), None);
    }
}
