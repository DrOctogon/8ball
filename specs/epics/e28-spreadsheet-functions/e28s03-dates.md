# Story e28s03: Date serials

**type:** feat · **risk:** P2 (3 BCP) · **context:** formula engine, Excel import

**Context:** Dates are serial numbers, so date parts are numeric functions; MONTH and YEAR are
in about 330,000 Ofgem formula cells.

## Requirements

#### ADDED: Engine functions
`YEAR`, `MONTH`, `DAY`, `DATE(year, month, day)`, `EDATE(start, months)`,
`EOMONTH(start, months)`, `DAYS(end, start)`, `WEEKDAY(serial, [type 1|2|3|11–17])`,
`NETWORKDAYS(start, end, [holidays])` on Excel's 1900 date system: serial 1 = 1900-01-01,
serial 60 = 1900-02-29 (Excel's leap-year bug), fractions (times) truncated, negative or
past 9999-12-31 → NaN. DATE adds 1900 to years 0–1899 and carries months and days over.

#### ADDED: Import
The functions pass through. A workbook in the 1904 date system (`date1904`) refuses cells calling
them ("1904 date system").

## Verification Script

1. `cargo test -p eightball-formula --test excel_functions`
2. `cargo test -p eightball-excel --test import dates`

## Acceptance

- Fixture values equal LibreOffice's to 1e-12 from 1900-03-01 on; before it LibreOffice has no
  1900-02-29 and the fixture holds Excel's documented values (listed).

## Out of scope

- TIME, WORKDAY(.INTL), NETWORKDAYS.INTL, DATEVALUE and text dates, YEARFRAC.
