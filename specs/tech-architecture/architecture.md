# Architecture

## Overview

```
┌──────────────────────── Interfaces ────────────────────────┐
│ Desktop app (Tauri 2 + React/TS)   CLI   MCP server   Python│
└───────────────┬──────────────────────┬──────────┬──────────┘
                │ Tauri commands/events │ stdio    │ PyO3
┌───────────────▼──────────────────────▼──────────▼──────────┐
│                    eightball-api (facade)                  │
│  open/save model · run · forecast · optimize · history · ai │
└──┬─────────┬──────────┬──────────┬──────────┬─────────┬────┘
   │         │          │          │          │         │
 model    formula     sim      forecast    optim      data      ai
 (schema, (parser →  (RNG,     (ETS,      (CMA-ES,   (DuckDB,  (LLM providers,
 YAML,    typed IR,  dists,    ARIMA,     NSGA-II,   import/   tools, ONNX
 Yjs doc) columnar   copulas,  MLR,       BO)        export,   TSFMs)
          eval)      stats)    screening)            connectors)
                         └──── store (SQLite: history, runs, receipts; Parquet results)
```

## Cargo workspace layout

```
crates/
  eightball-model     # model types, YAML (de)serialization, JSON Schema, validation, hashing
  eightball-formula   # Excel-compatible formula parser → typed IR → DAG → vectorized evaluator
  eightball-stats     # distributions, RNG (Philox), LHS/Sobol, copulas, fitting, descriptive stats
  eightball-sim       # simulation runner, streaming results, precision control, sensitivity, capability
  eightball-forecast  # screening, seasonality, classic/ETS, ARIMA, MLR, events, validation, intervals
  eightball-optim     # decision vars, objectives, chance constraints, CMA-ES, NSGA-II, BO
  eightball-data      # DuckDB embedding, importers/exporters, connectors (feature-gated, opt-in)
  eightball-store     # SQLite history/branches, run receipts, Parquet result store
  eightball-ai        # LLM provider layer and validated assistant workflows
  eightball-tsfm      # pinned local Chronos-Bolt Tiny ONNX runtime + model cache
  eightball-secrets   # OS keychain boundary (env override for CI/headless)
  eightball-api       # facade used by every interface
  eightball-cli       # `8ball` binary
  eightball-mcp       # MCP server (stdio)
  eightball-py        # PyO3 bindings → `eightball` Python package (maturin)
apps/
  desktop/            # Tauri 2 shell + React/TypeScript UI
oracles/              # dev-only Python scripts generating SciPy/statsmodels fixtures
templates/            # Crystal Ball tutorial-equivalent models
```

## Key design decisions (see `specs/adr/`)

1. **Tauri desktop, local only** — ADR-0001.
2. **Rust core shared by all interfaces** — ADR-0002.
3. **Model-as-text source of truth; grid is a view** — ADR-0003; format in `model-format.md`.
4. **Own formula engine compiled to a columnar IR** — ADR-0004. Each variable is evaluated as a vector over a block of trials (e.g. 4,096), not cell-by-cell per trial. This is the main speed win over spreadsheet-recalc simulators.
5. **Counter-based RNG (Philox4x32-10)** keyed by (seed, assumption id, trial index) → results independent of thread count and block size → bit-identical replay — ADR-0005.
6. **Yjs document for in-app model state** (undo/redo, future P2P collab) serialized to YAML on save — ADR-0006.
7. **Provider-agnostic AI, local default** — ADR-0007.
8. **MIT license; all dependencies MIT/Apache/BSD-compatible** — ADR-0008.

## Simulation pipeline

1. Parse model → validate → build DAG of assumptions, formulas, outputs; detect cycles.
2. Compile formulas to typed IR (f64 vectors, bool masks, categorical); constant-fold.
3. For each trial block (parallel via rayon): draw samples per assumption (MC/LHS/Sobol) → apply correlation (Iman-Conover or copula) → evaluate IR in topological order → append outputs to per-output streaming accumulators (t-digest for quantiles, Welford for moments, reservoir for scatter).
4. Emit progress events every N ms to UI (histogram bins, stats, certainty).
5. Precision control checks CI half-widths per block.
6. On finish: write Parquet of sampled assumptions + outputs (optional, size-capped), receipt JSON, sensitivity (rank corr, contribution to variance, optional Sobol via Saltelli design).

## Forecast pipeline

Import series → screen (outliers, missing) → detect seasonality (ACF, Ljung-Box) → fit candidate methods in parallel → validate (holdout/lead/rolling origin) → rank by chosen error measure → intervals → optional ensemble → store; can be referenced from model as `forecast:` assumption producing stochastic paths.

## Optimization pipeline

Decision variables + objective (statistic of output) + constraints + chance constraints → optimizer proposes candidates → each candidate evaluated with **common random numbers** (same seeds) and adaptive trial counts → streaming solution log → Pareto frontier for multi-objective.

## Frontend

| Concern | Choice | License |
|---|---|---|
| Framework | React + TypeScript + Vite | MIT |
| Grid | Glide Data Grid (canvas) | MIT |
| Code editor | CodeMirror 6 with YAML + JSON Schema completion | MIT |
| Charts | Apache ECharts (canvas/WebGL) | Apache-2.0 |
| State/collab doc | Yjs | MIT |
| Styling | Tailwind + Radix primitives | MIT |
| Command palette | cmdk | MIT |

## Backend dependencies (candidates)

| Concern | Crate | License |
|---|---|---|
| Parallelism | rayon | MIT/Apache |
| Arrays / linear algebra | ndarray, faer | MIT/Apache |
| Special functions / dists | statrs (+ own impls where precision insufficient) | MIT |
| Arrow / Parquet | arrow-rs, parquet | Apache-2.0 |
| SQL engine / import | duckdb-rs | MIT |
| Excel/ODS read | calamine | MIT |
| History store | rusqlite | MIT |
| ONNX runtime | ort | MIT/Apache |
| HTTP (opt-in features) | reqwest | MIT/Apache |
| Python bindings | pyo3 + maturin | MIT/Apache |
| YAML | serde_yaml successor (e.g. serde_yml / yaml-rust2) — evaluate | MIT/Apache |
| JSON Schema | schemars | MIT |

## Testing strategy

- **Oracle tests**: `oracles/` Python scripts (SciPy, statsmodels, statsforecast) generate JSON fixtures committed to repo; Rust tests compare within tolerances.
- **Statistical tests**: KS/AD goodness-of-fit on sampler output with fixed seeds.
- **Template parity tests**: Crystal Ball tutorial models vs documented results.
- **Determinism tests**: same receipt → identical bytes across thread counts.
- **Interface parity test**: enumerate API facade operations; assert each is exposed in CLI, MCP, Python, and UI command registry.
- **Property tests**: proptest on formula parser and evaluator.

## Security & privacy

- No telemetry. No network unless a user enables a connector or cloud LLM; UI shows a network indicator.
- API keys stored in OS keychain (Tauri stronghold/keyring).
- LLM tool calls are restricted to the facade's declared operations; destructive actions require confirmation.
