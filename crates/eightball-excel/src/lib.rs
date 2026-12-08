//! # eightball-excel
//!
//! Turn a spreadsheet model (.xlsx, .xlsm, .xls, .ods) into an 8ball model. Starting from the
//! output cells, the importer walks their precedents across sheets: formula cells become
//! `formulas` (Excel syntax, references rewritten to node names), the constants they read become
//! `inputs` (a blank cell reads as 0), the chosen cells become `outputs`, and `grid` maps the
//! outputs' sheet. Every cell that does not convert exactly is listed in an [`ImportReport`] with
//! a fixed reason; nothing is dropped silently. Inputs marked [`Uncertain`] become assumptions
//! under the user's name. The importer never writes files.
//!
//! ```no_run
//! use eightball_excel::{ImportOptions, import};
//!
//! let mut options = ImportOptions::default();
//! options.outputs = vec!["Model!C9".parse().unwrap()];
//! let (model, report) = import("model.xlsx".as_ref(), &options).unwrap();
//! println!("{} of {} formula cells converted", report.summary.converted, report.summary.formula_cells);
//! # let _ = model;
//! ```
//!
//! What converts: arithmetic, comparisons, `%` and `^`; the functions 8ball supports
//! ([`eightball_formula::Func`]); ranges inside aggregates (expanded to node lists, skipping blank,
//! text and logical cells as Excel does); `SUMPRODUCT` (a sum of products); `INDEX` on a 1-D range
//! (`CHOOSE`); references to other sheets (node names prefixed with the sheet); `#N/A` (NaN,
//! reported as approximated).
//!
//! Lookups: the table of `VLOOKUP`/`HLOOKUP` with a numeric key becomes one table input (named
//! from the range's defined name, else the label left of its top-left cell, else
//! `<sheet>_<A1>_<B9>`; the report's `names` maps `Sheet!A1:B9` to it). Formula cells in the key
//! column/row or a column/row a lookup returns become node references of the table (an
//! `InputValue::RefTable`, read per trial); blank cells read 0, and text in a column no lookup
//! returns is stored as 0. An empty 4th argument (`VLOOKUP(k,t,2,)`) becomes
//! `FALSE`. Approximate match needs the key column/row sorted ascending, as in 8ball; on an
//! unsorted table Excel's answer is arbitrary, so the lookup is refused (lookup table not sorted
//! for approximate match) unless it is the whole formula, its key and column are constants or
//! cells, and exact match gives the workbook's cached value: then it is imported as exact match
//! and reported approximated. A constant text key (a literal or a constant text cell) on a table
//! whose first column/row is text folds to a reference to the cell it finds, so a constant found
//! cell is an input holding the found value (reported folded). With approximate match, a key the
//! table lacks folds to the last key below it in Excel's case-insensitive text order, and below
//! the first key it is `#N/A` (NaN, approximated); the order is only used where Excel's
//! documented sort order and LibreOffice's collation agree (letters, digits, space, ASCII
//! punctuation against letters), so a key whose place depends on a hyphen, an apostrophe,
//! punctuation or space against a digit, two punctuation marks or a non-ASCII character is
//! refused (text lookup key order not certain). An exact-match key the table lacks, a
//! non-literal column index and every other text key are refused (text lookup key). A constant
//! number or blank key on a text-keyed table is Excel's `#N/A` (NaN, approximated).
//!
//! Conditional aggregates (`SUMIF`, `SUMIFS`, `COUNTIF`, `COUNTIFS`, `AVERAGEIFS`, `MINIFS`,
//! `MAXIFS`): ranges of one shape (`SUMIF`'s sum range resized as Excel does), clipped to the used
//! area. A criterion whose outcome is known for every cell (constant criterion on constant cells)
//! is evaluated at import with Excel's rules (numbers as LibreOffice compares them, text
//! case-insensitively with wildcards, blanks); when all are known the cell is `SUM`/`AVERAGE`/
//! `MIN`/`MAX` of the selected cells or a count (folded when a criterion is text). Otherwise it is
//! the engine function over table inputs: criteria ranges with blank and text cells as missing
//! values (`non_numeric_cell: NA()`), the value range, and a 0/1 mask of what is known. Matches
//! Excel and LibreOffice may decide differently are refused ([`Reason::UncertainCriteria`]).
//!
//! `MATCH` with a constant key over constant cells folds to the position (text keys, also built
//! with `&`, `LEFT`, `RIGHT`, `MID` from constants: case-insensitive with wildcards, reported
//! folded; a miss is `#N/A`, approximated); otherwise the engine's `MATCH` on the range with blank
//! and text cells missing. `INDEX` with constant indexes folds to the cell, else reads a table
//! input narrowed to a constant row or column; text cells an exact `MATCH` index cannot reach are
//! allowed, others refused. A text fallback of `IFERROR`/`IFNA` is display text (0), and
//! `IF(c="-", 0, c)` over a formula cell is `c` (approximated).
//!
//! Dates are serial numbers; the date functions pass through, except in a workbook using the 1904
//! date system, where cells calling them are refused ([`Reason::Date1904`]).
//!
//! Text: a constant cell compared with a literal by `=` or `<>`, where the cell or the literal is
//! text (`B5="Yes"`, `"yes"<>B5`, `B5=0`), folds into a boolean input
//! `<switch cell's name>_is_<literal>` holding Excel's case-insensitive result (`<>` reads it
//! through `NOT`), reported folded with the cell and its text. A text literal branch of `IF`
//! (`IF(x>0, x, " ")`) imports as 0, reported approximated (display text treated as 0); aggregates
//! still skip a cell whose cached value is that text. Other text (e34) imports as engine text:
//! literals, `&`, the text functions, `IF` with only text branches, a constant text cell as a text
//! input, a formula cell's text compared per trial. Where text and numbers mix (text in
//! arithmetic, `=` between text and a number) the engine rejects the cell (`E028`), which is then
//! refused; a text-valued formula cell that does not import is presentation when no imported cell
//! reads it, else refused.
//!
//! Circular references: refused (circular reference, members listed) unless
//! [`ImportOptions::iterate`] is set. Then each cycle's cells become ordinary formulas, the model
//! gets `settings.iteration` with the workbook's iteration count and max change (`calcPr`
//! `iterateCount`/`iterateDelta` in .xlsx; Excel's 100 and 0.001 when absent and for .xls/.ods),
//! and every member is reported approximated (iterated to tolerance, members listed). Like Excel,
//! 8ball iterates from the workbook's last values (`settings.iteration.initial`, from the cached
//! values; members without a number start at 0), but in name order, so they agree to the
//! iteration tolerance, not exactly. A cycle that reads a refused cell is refused whole.
//!
//! A cell with several notes is listed once: its first approximation, else its first folding.
//! Refused, each with its own [`Reason`]: other functions, references to other workbooks or
//! missing sheets, data tables, array formulas, `INDIRECT`/`OFFSET`, circular references (without
//! `iterate`), `#REF!` (a literal, an error constant or a table argument: "#REF! (reference to
//! deleted cells)") and other error values, and every cell that depends on a refused cell. With
//! [`ImportOptions::ref_as_missing`], a `#REF!` literal or lookup table argument imports as NaN
//! instead, reported approximated ("#REF! treated as missing"); a constant cell or lookup table
//! cell holding `#REF!` stays refused.

use std::fmt;
use std::path::{Path, PathBuf};
use std::str::FromStr;

use indexmap::IndexMap;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

mod criteria;
mod import;
mod mark;
mod names;
mod translate;
mod workbook;

pub use import::{formula_cells, import};
pub use mark::Uncertain;

/// A cell in a workbook, written `Sheet!A1` (quotes around the sheet name are optional).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct CellRef {
    pub sheet: String,
    /// 0-based row.
    pub row: u32,
    /// 0-based column.
    pub col: u32,
}

impl FromStr for CellRef {
    type Err = ImportError;

    fn from_str(s: &str) -> Result<Self, ImportError> {
        let bad = || ImportError::InvalidCell(s.to_string());
        let (sheet, cell) = s.rsplit_once('!').ok_or_else(bad)?;
        let sheet = match sheet.strip_prefix('\'').and_then(|q| q.strip_suffix('\'')) {
            Some(q) => q.replace("''", "'"),
            None => sheet.to_string(),
        };
        let (row, col) = workbook::parse_a1(cell).ok_or_else(bad)?;
        if sheet.is_empty() {
            return Err(bad());
        }
        Ok(CellRef { sheet, row, col })
    }
}

impl<'de> Deserialize<'de> for CellRef {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        String::deserialize(d)?
            .parse()
            .map_err(serde::de::Error::custom)
    }
}

impl Serialize for CellRef {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_str(self)
    }
}

impl fmt::Display for CellRef {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}!{}", self.sheet, workbook::a1((self.row, self.col)))
    }
}

/// A formula cell of a workbook (see [`formula_cells`]).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct FormulaCell {
    pub cell: CellRef,
    /// `=…`
    pub formula: String,
    /// Imported as an output when no outputs are given: on the first sheet and read by no
    /// other formula.
    pub default_output: bool,
}

/// Where the report of an imported model is written: `model.8ball.yaml` → `model.import.json`.
pub fn report_path(model: &Path) -> PathBuf {
    let name = model
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let stem = [
        ".8ball.yaml",
        ".8ball.yml",
        ".8ball.json",
        ".yaml",
        ".yml",
        ".json",
    ]
    .iter()
    .find_map(|s| name.strip_suffix(s))
    .unwrap_or(&name);
    model.with_file_name(format!("{stem}.import.json"))
}

/// What to import. Construct with `ImportOptions::default()` and set fields; more options
/// are added by later releases.
#[derive(Debug, Clone, Default)]
#[non_exhaustive]
pub struct ImportOptions {
    /// Output cells. Default: every formula cell on [`sheet`](Self::sheet) that no other
    /// formula reads.
    pub outputs: Vec<CellRef>,
    /// Sheet whose unread formula cells are the default outputs (default: the first sheet).
    /// Ignored when `outputs` is given; the grid maps the first output's sheet.
    pub sheet: Option<String>,
    /// Imported inputs to turn into assumptions.
    pub uncertain: Vec<Uncertain>,
    /// Import circular references as formulas solved by iteration (`settings.iteration` with
    /// the workbook's iteration count and max change). Default: refuse them.
    pub iterate: bool,
    /// Import `#REF!` (a literal, or a lookup table argument) as NaN, reported approximated
    /// ("#REF! treated as missing"), so cells beside it on an untaken branch import. Default:
    /// refuse it. A constant cell or a lookup table cell holding `#REF!` stays refused.
    pub ref_as_missing: bool,
}

#[derive(Debug, thiserror::Error)]
pub enum ImportError {
    #[error("cannot read {path}: {message}")]
    Read { path: String, message: String },
    #[error("unsupported file type '{0}' (supported: xlsx, xlsm, xls, ods)")]
    Unsupported(String),
    #[error("the workbook has no worksheets")]
    NoWorksheets,
    #[error("no sheet named '{0}'")]
    UnknownSheet(String),
    #[error("invalid cell '{0}' (expected Sheet!A1)")]
    InvalidCell(String),
    /// An uncertain cell that cannot be marked, or a malformed one.
    #[error("{0}")]
    Uncertain(String),
    /// The imported model failed validation; a bug in the importer.
    #[error("the imported model is invalid: {0}")]
    InvalidModel(String),
}

/// How a cell came across.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    /// Converted exactly (counted, not listed).
    Converted,
    /// Converted with a stated difference from Excel.
    Approximated,
    /// Replaced by a constant or boolean input at import.
    Folded,
    /// Display-only (text) cell that no imported cell reads.
    Presentation,
    /// Not imported.
    Refused,
}

/// Why a cell is listed in the report. Serialized as its fixed phrase (see `Display`), so
/// reports can be grouped by reason.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Reason {
    /// `#N/A` imported as NaN.
    NotAvailableAsNan,
    /// A function 8ball does not support (Excel name).
    UnsupportedFunction(String),
    ExternalLink,
    MissingSheet,
    DataTable,
    ArrayFormula,
    IndirectOrOffset,
    CircularReference,
    /// On a circular reference imported with [`ImportOptions::iterate`]: solved by iteration, so
    /// the value matches Excel's to the iteration tolerance.
    IteratedToTolerance,
    /// Text used where 8ball needs a number (a text constant read by a formula, a text literal
    /// outside the patterns below, a text-valued formula cell an imported cell reads).
    TextValue,
    /// A text literal branch of IF (`IF(x>0, x, " ")`), imported as 0.
    DisplayTextAsZero,
    /// A constant text cell compared with a literal (`B5="Yes"`), folded into a boolean input.
    TextSwitch {
        /// `Sheet!A1` of the switch cell.
        cell: String,
        /// The switch cell's text.
        text: String,
        /// The boolean input that replaces the comparison.
        input: String,
    },
    /// `IF(X = "lit", a, b)` with a text and a number branch, where X is a constant text cell
    /// (`Sheet!A1`, or reached through reference-only formulas) that the condition always sends
    /// to one branch: folded to that branch.
    UnreachableBranch {
        cell: String,
        text: String,
    },
    /// A lookup of a constant text key, folded to the cell it finds (`Sheet!A1`).
    TextLookup {
        key: String,
        cell: String,
    },
    /// A conditional aggregate (SUMIFS, COUNTIF, …) whose text criterion was evaluated at import
    /// over constant cells.
    TextCriterion {
        criterion: String,
    },
    /// A date function in a workbook using the 1904 date system (8ball's dates are Excel's 1900
    /// serial numbers).
    Date1904,
    /// A conditional aggregate whose ranges have different shapes.
    CriteriaShapes,
    /// A criterion whose match Excel and LibreOffice may decide differently or that 8ball cannot
    /// decide: text Excel may read as a number or date (in a range with a numeric criterion, or
    /// as the criterion), logical cells, a wildcard that could match a number, an ordered text
    /// criterion (`">abc"`), a text criterion on formula cells that may show text.
    UncertainCriteria,
    /// A lookup whose key is text but not a constant (a formula), a constant text key with a
    /// non-literal column index, a key exact match does not find, or a key the table lacks on a
    /// table with non-text keys.
    TextLookupKey,
    /// Approximate match of a constant text key the table lacks, where its place among the
    /// table's keys depends on characters Excel and LibreOffice may order differently (hyphen,
    /// apostrophe, punctuation or space against digits, punctuation against punctuation,
    /// non-ASCII).
    TextLookupOrder,
    /// Approximate match on a table whose key column/row is not sorted ascending.
    LookupNotSorted,
    /// Approximate match on an unsorted table imported as exact match because the workbook's
    /// value equals the exact match.
    UnsortedLookupAsExact,
    /// A text-valued formula cell no imported cell reads.
    PresentationText,
    /// An error literal or error constant other than `#N/A` and `#REF!`.
    ErrorValue,
    /// `#REF!`: a reference whose cells were deleted (literal, constant or table argument).
    BrokenReference,
    /// `#REF!` (a literal or a table argument) imported as NaN with
    /// [`ImportOptions::ref_as_missing`].
    RefAsMissing,
    /// A multi-cell range where one value is expected (implicit intersection).
    RangeOutsideAggregate,
    /// `INDEX` with a row and a column, or on a 2-D range.
    Index2D,
    SumproductShapes,
    /// A name that is not a defined name for a cell or range of this workbook.
    UnknownName,
    /// Range operator, array literal, LAMBDA, structured table reference, …
    UnsupportedConstruct,
    Unparseable,
    /// The translated formula did not compile in 8ball.
    RejectedByEngine,
    /// The engine rejects the formula for mixing text and numbers (E028): text in arithmetic or
    /// a numeric argument, an IF with a text and a number branch, text compared with a number.
    TextAsNumber,
    /// A number written as text (`&`, LEFT/MID/…, TEXT "General") that is not a literal or
    /// constant cell between 0.001 and 1e15 (or a whole number below 1e15): outside that range
    /// Excel and LibreOffice switch to exponent notation, which differs.
    NumberAsTextRange,
    /// VALUE of text that is not a literal or constant cell holding a plain decimal: thousands
    /// separators, currency, percent and dates are read by locale.
    LocaleValue,
    /// A precedent (`Sheet!A1`) is refused.
    DependsOnRefused(String),
}

impl fmt::Display for Reason {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Reason::NotAvailableAsNan => write!(f, "#N/A imported as NaN"),
            Reason::UnsupportedFunction(name) => write!(f, "function {name} is not supported"),
            Reason::ExternalLink => write!(f, "reference to another workbook"),
            Reason::MissingSheet => write!(f, "reference to a missing sheet"),
            Reason::DataTable => write!(f, "data table"),
            Reason::ArrayFormula => write!(f, "array formula"),
            Reason::IndirectOrOffset => write!(f, "INDIRECT or OFFSET reference"),
            Reason::CircularReference => write!(f, "circular reference"),
            Reason::IteratedToTolerance => write!(f, "iterated to tolerance"),
            Reason::TextValue => write!(f, "text value"),
            Reason::DisplayTextAsZero => write!(f, "display text treated as 0"),
            Reason::TextSwitch { cell, text, input } => {
                write!(
                    f,
                    "text switch {cell} ({text:?}) folded to boolean input {input}"
                )
            }
            Reason::UnreachableBranch { cell, text } => {
                write!(
                    f,
                    "unreachable branch folded: {cell} is the constant text {text:?}"
                )
            }
            Reason::TextLookup { key, cell } => {
                write!(f, "lookup of constant text key {key:?} folded to {cell}")
            }
            Reason::TextCriterion { criterion } => {
                write!(f, "text criterion {criterion:?} folded")
            }
            Reason::CriteriaShapes => write!(f, "criteria ranges of different sizes"),
            Reason::Date1904 => write!(f, "1904 date system"),
            Reason::UncertainCriteria => write!(f, "criteria match not certain"),
            Reason::TextLookupKey => write!(f, "text lookup key"),
            Reason::TextLookupOrder => write!(f, "text lookup key order not certain"),
            Reason::LookupNotSorted => write!(f, "lookup table not sorted for approximate match"),
            Reason::UnsortedLookupAsExact => write!(
                f,
                "approximate match on an unsorted table imported as exact match (equals the workbook value)"
            ),
            Reason::PresentationText => write!(f, "text not read by an imported cell"),
            Reason::ErrorValue => write!(f, "error value"),
            Reason::BrokenReference => write!(f, "#REF! (reference to deleted cells)"),
            Reason::RefAsMissing => write!(f, "#REF! treated as missing"),
            Reason::RangeOutsideAggregate => write!(f, "range outside an aggregate"),
            Reason::Index2D => write!(f, "INDEX with row and column"),
            Reason::SumproductShapes => write!(f, "SUMPRODUCT ranges of different sizes"),
            Reason::UnknownName => write!(f, "unknown defined name"),
            Reason::UnsupportedConstruct => write!(f, "unsupported construct"),
            Reason::Unparseable => write!(f, "formula does not parse"),
            Reason::RejectedByEngine => write!(f, "formula rejected by the 8ball engine"),
            Reason::TextAsNumber => write!(f, "text used as a number"),
            Reason::NumberAsTextRange => write!(f, "number to text outside the exact range"),
            Reason::LocaleValue => write!(f, "locale-dependent VALUE"),
            Reason::DependsOnRefused(cell) => write!(f, "depends on refused cell {cell}"),
        }
    }
}

impl Serialize for Reason {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_str(self)
    }
}

/// One cell that is not a plain conversion.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ReportEntry {
    /// `Sheet!A1`.
    pub cell: String,
    /// The cell's formula (`=…`); `None` for a constant cell.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub formula: Option<String>,
    pub status: Status,
    pub reason: Reason,
    /// The node the cell became, if any.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub node: Option<String>,
    /// Members (`Sheet!A1`) of the circular reference the cell is on.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub cycle: Vec<String>,
}

/// Counts over the workbook's formula cells.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Summary {
    pub formula_cells: usize,
    pub converted: usize,
    pub approximated: usize,
    pub folded: usize,
    pub presentation: usize,
    pub refused: usize,
    /// Formula cells outside the precedents of the outputs (not part of this import).
    pub not_imported: usize,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ImportReport {
    /// Workbook file name.
    pub workbook: String,
    pub summary: Summary,
    /// Every imported cell that is not converted exactly (formula cells, and constants a formula
    /// reads that cannot become inputs), in sheet, row, column order.
    pub cells: Vec<ReportEntry>,
    /// Every imported cell (`Sheet!A1`, all sheets) → its node name; a lookup table's range
    /// (`Sheet!A1:B9`) → its table input.
    pub names: IndexMap<String, String>,
}
