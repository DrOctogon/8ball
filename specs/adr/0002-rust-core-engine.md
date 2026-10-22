# ADR-0002: Rust core engine shared by all interfaces

- Status: Accepted (2026-10-22)
- Decision: Implement model, formula, statistics, simulation, forecasting, and optimization in Rust crates behind a single `eightball-api` facade.
- Rationale: performance (rayon, SIMD-friendly columnar eval), one implementation for desktop/CLI/MCP/Python, optional WASM target. User is comfortable with Rust.
- Trade-off: ARIMA/ETS/optimizers must be (re)implemented rather than reused from Python. Mitigation: oracle fixtures from SciPy/statsmodels/statsforecast; port well-documented algorithms (Hyndman & Khandakar auto-ARIMA, Hyndman ETS framework).
