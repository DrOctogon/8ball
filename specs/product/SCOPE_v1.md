# v1 Scope

## In scope

- **Desktop app** (Tauri 2 + React/TypeScript) for macOS, Windows, Linux. Local only.
- **Rust engine**: model format, formula language, vectorized simulation, distributions, correlation, sensitivity, process capability, precision control.
- **Forecasting** at Crystal Ball Predictor parity (classic, ETS/Holt-Winters, ARIMA/SARIMA, regression, events, screening, validation).
- **Optimization** at OptQuest workflow parity using CMA-ES, NSGA-II, Bayesian optimization.
- **Authoring**: both spreadsheet grid and model-as-code, kept in sync.
- **Data**: import CSV/TSV/XLSX/ODS/JSON/Parquet/Arrow/SQLite/DuckDB via embedded DuckDB; export CSV/Parquet/PNG/SVG/HTML/PDF.
- **Reproducibility**: run receipts, version history with branches and result diffs.
- **Interfaces**: desktop app, `8ball` CLI, MCP server, Python package.
- **AI**: provider-agnostic LLM layer — Ollama/LM Studio/llama.cpp default; Anthropic/OpenAI/Gemini/OpenRouter opt-in (BYO key). NL model building, elicitation, explanations, linting.
- **Time-series foundation model:** Chronos-Bolt Tiny running locally via ONNX, downloaded on demand and ensembled with classical methods (ADR-0010). TimesFM and Granite TTM are v1.1 candidates.
- **Data connectors** (opt-in, network): FRED, World Bank, SEC EDGAR, Alpha Vantage / Polygon / Tiingo (BYO key).
- **Templates**: Crystal Ball tutorial equivalents (Futura Apartments, Vision Research, Process Quality, Packaging Pump).

## Out of scope (v1)

- Realtime collaboration → v2 via LAN peer-to-peer (Yjs over WebRTC). v1 still uses a Yjs document internally so v2 needs no rewrite.
- Hosted/cloud service of any kind.
- SPSS `.sav`/`.sps` compatibility; SPSS inferential statistics procedures.
- Crystal Ball workbook (`.xls` with CB definitions) import.
- R package, Excel/Sheets add-ins.
- Decision table, 2D simulation tool (v1.x).
- File encryption.

## Performance targets (initial, to validate in M1)

| Workload | Target |
|---|---|
| 100 assumptions, 500 formula nodes, 100k trials (LHS) | < 2 s on 8-core laptop |
| 1M trials, same model | < 15 s, streaming first chart < 200 ms |
| Model edit → re-run preview (10k trials) | < 300 ms |
| Auto-forecast 1 series × 500 points, all methods incl. auto-ARIMA | < 1 s |
| Auto-forecast 1,000 series × 120 points | < 30 s |
| Optimization: 200 candidates × 5k trials | < 60 s |
| App cold start | < 1.5 s; installer < 30 MB (excl. optional ONNX models) |

## Success criteria

1. All four Crystal Ball tutorial models reproduce reference results within Monte Carlo tolerance.
2. Distribution, forecasting, and statistics outputs match SciPy/statsmodels oracle fixtures within documented tolerances.
3. Any run replays bit-identically from its receipt on the same platform, and statistically identically across platforms.
4. Every UI action is reachable via CLI and MCP (checked by an automated parity test).
5. App works fully with network disabled (cloud LLMs/connectors gracefully unavailable).
