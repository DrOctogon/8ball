# ADR-0002: Rust core engine shared by all interfaces

- Status: Accepted (2026-10-22), with implementation clarification below

**Implementation clarification (2026-10-29):** the shared Rust-core decision is implemented, but no `eightball-api` facade crate exists. CLI/Tauri handlers call domain libraries directly; Python reuses MCP dispatch in-process. The named facade below records the original design intent, not a current crate. See [architecture](../tech-architecture/architecture.md).

## Original decision

- Decision: Implement model, formula, statistics, simulation, forecasting, and optimization in Rust crates behind a single `eightball-api` facade.
- Rationale: performance (rayon, SIMD-friendly columnar eval), one implementation for desktop/CLI/MCP/Python, optional WASM target. User is comfortable with Rust.
- Trade-off: ARIMA/ETS/optimizers must be (re)implemented rather than reused from Python. Mitigation: oracle fixtures from SciPy/statsmodels/statsforecast; port well-documented algorithms (Hyndman & Khandakar auto-ARIMA, Hyndman ETS framework).
