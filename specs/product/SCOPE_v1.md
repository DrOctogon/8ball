# v1 scope and release gates

This is the intended v1 testing-candidate scope, not a statement that every release gate has passed. Source packages are versioned `1.0.0-rc.1`; publication is pending while `v2` development continues. Implementation details and unimplemented targets are tracked in [state](../state.yaml), [architecture](../tech-architecture/architecture.md) and the [parity matrix](parity-matrix.md).

## In scope

- **Desktop app** (Tauri 2 + React/TypeScript), local only. macOS/Windows/Linux are targets; a local macOS bundle was checked, not all remote installers.
- **Rust engine**: model format, formula language, vectorized simulation, distributions, correlation, sensitivity, process capability, precision control.
- **Forecasting** with Predictor-style classic smoothing, ARIMA/SARIMA, regression, events, screening and validation. Exact proprietary-workbook parity remains qualified.
- **Optimization** with OptQuest-style workflows using CMA-ES, NSGA-II, Bayesian optimization and grid search; not Oracle's proprietary search implementation.
- **Authoring**: both spreadsheet grid and model-as-code, kept in sync.
- **Data**: Rust readers for CSV/TSV/text, Excel/ODS, JSON, Parquet and read-only SQLite (ADR-0009); CSV/JSON run export and HTML reports. DuckDB, Arrow IPC, Parquet result writing and PDF report polish are not implemented.
- **Reproducibility**: run receipts, version history with branches and result diffs.
- **Interfaces**: desktop app, `8ball` CLI, MCP server, Python package.
- **AI**: local-first Ollama/LM Studio/llama.cpp, explicit OpenAI/Anthropic or configured OpenAI-compatible endpoints (BYO key where required). Model building/repair, elicitation, explanations and review.
- **Time-series foundation model:** Chronos-Bolt Tiny running locally via ONNX, downloaded on demand and ensembled with classical methods (ADR-0010). TimesFM and Granite TTM are v1.1 candidates.
- **Data connectors** (opt-in, network): FRED, World Bank, SEC EDGAR, Alpha Vantage / Polygon / Tiingo (BYO key).
- **Templates**: Futura Apartments, Vision Research and Process Quality reference checks. Packaging Pump remains blocked on source values; Toledo Gas and Shampoo Sales use synthetic stand-ins.

## Out of scope (v1)

- Realtime collaboration remains future work; Yjs/WebRTC are proposed, not present in v1 model state.
- Hosted/cloud service of any kind.
- SPSS `.sav`/`.sps` compatibility; SPSS inferential statistics procedures.
- Crystal Ball workbook (`.xls` with CB definitions) import.
- R package, Excel/Sheets add-ins.
- Decision table, 2D simulation tool (v1.x; implemented on the unreleased `v2` branch, not in the v1 candidate).
- File encryption.

## Performance targets (initial proposals, not release guarantees)

These targets are retained for planning. Fresh measurements (`scripts/bench.py`, recorded in `state.yaml`) meet the two simulation rows and miss the multi-series row (45–59 s for 1,000 × 120, all methods). That miss is accepted (state.yaml D21): meeting it would change auto-ARIMA model selection; latency, cold-start and installer rows are not measured.

| Workload | Target |
|---|---|
| 100 assumptions, 500 formula nodes, 100k trials (LHS) | < 2 s on 8-core laptop |
| 1M trials, same model | < 15 s, streaming first chart < 200 ms |
| Model edit → re-run preview (10k trials) | < 300 ms |
| Auto-forecast 1 series × 500 points, all methods incl. auto-ARIMA | < 1 s |
| Auto-forecast 1,000 series × 120 points | < 30 s (accepted miss, D21) |
| Optimization: 200 candidates × 5k trials | < 60 s |
| App cold start | < 1.5 s; installer < 30 MB (excl. optional ONNX models) |

## Success criteria (release gates, not all satisfied)

1. Tutorial models reproduce reference results within justified tolerances; exact four-tutorial parity cannot pass until missing source workbooks/formulas are available.
2. Distribution, forecasting, and statistics outputs match SciPy/statsmodels oracle fixtures within documented tolerances.
3. Any run replays bit-identically from its receipt on the same platform, and statistically identically across platforms.
4. Core analysis operations are shared across interfaces. The current automated parity test covers MCP/Python tool coverage, not every desktop action or new v2 control.
5. App works with network disabled for local operations. `scripts/offline-check.sh` now automates this for the CLI/MCP engine (CI job `offline`); the native desktop app is not covered by it. Explicit cloud/connector/model-install actions may fail offline.

Long-format panels, expanding-window backtests, monitoring metrics imports and bottom-up reconciliation are unreleased v2 additions, not changes to these v1 publication gates. See the [v2 guide](../../docs/v2.md).
