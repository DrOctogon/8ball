# ADR-0009: Pure-Rust data readers in v1; DuckDB optional later

- Status: Accepted (2026-10-22). The user was offered the choice and did not object to the recommended default.
- Context: architecture.md planned DuckDB for import and SQL transforms. DuckDB is about 1M lines of C++, which means long CI builds and roughly 1 GB of build output, on a development machine that is short of disk.
- Decision: import with pure-Rust readers in `eightball-data`: `csv` (CSV/TSV), `calamine` (XLSX/XLS/ODS) and `serde_json` (JSON records). Parquet (`parquet`/`arrow`) and SQLite (`rusqlite`) follow in the same crate. SQL transforms and DuckDB become an optional, feature-gated add-on after v1.
- Consequences: no in-app SQL in v1. Imports are light and portable, including to WASM later.

## Update (2026-10-23)

Parquet (`parquet`, record API without Arrow; snappy, gzip, LZ4 and zstd codecs) and SQLite
(`rusqlite`, bundled, read-only connection; a table name or a read-only `SELECT`/`WITH` query in
place of the sheet name) are implemented. Arrow IPC/Feather is not: it would need the `arrow`
crate for one more format.
