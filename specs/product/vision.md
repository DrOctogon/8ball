# 8ball — Product Vision

**One line:** An open-source (MIT), local-first desktop tool for Monte Carlo risk simulation, time-series forecasting, and optimization under uncertainty — built for financial analysts, data scientists, and AI agents alike.

## Reference products

| Reference | Source guides in repo root | What we take from it |
|---|---|---|
| Oracle Crystal Ball (simulation) | `crystal_ball_tutorials.pdf`, `MonteCarloSimulationinCrystal_Ball_7.3_UK.pdf` | Assumptions → forecasts → certainty, sensitivity, process capability, OptQuest workflow |
| Oracle Crystal Ball Predictor | `CBPUG.pdf`, `cb_predictor_user.pdf` | Auto time-series forecasting: classic methods, ARIMA, regression, events, screening |
| IBM SPSS Statistics 28 | `IBM_SPSS_Statistics_Brief_Guide.pdf`, `IBM_SPSS_Statistics_Core_System_User_Guide.pdf` | Data handling, reproducible syntax, output management — **v1 borrows only data import/wrangling + reproducibility ideas**; SPSS statistics procedures are post-v1 |

## Users

1. **Financial analysts** — spreadsheet-native; need a grid, distribution gallery, certainty grabbers, fast visual answers.
2. **Data scientists** — need a Python API, Arrow/Parquet interop, reproducible runs, scriptable models.
3. **AI agents** — need a text model format with a JSON Schema, a CLI, and an MCP server with full feature parity to the UI.

## Principles

- **Local only.** All compute and data stay on the machine. Every network feature (cloud LLMs, data connectors) is opt-in and visibly flagged.
- **Model-as-text is the source of truth.** The grid is a view of a diffable `.8ball.yaml` file; agents and git work natively.
- **Reproducible by construction.** Every run emits a receipt (model hash, seed, engine version, platform) and replays bit-identically.
- **Agent parity.** Every UI action has a CLI / MCP / Python equivalent.
- **Correctness is tested against oracles** (SciPy, statsmodels, statsforecast) and against the Crystal Ball tutorial models.
- **At par, then better.** Match the reference workflows first; differentiate on speed, UX, AI assistance, and reproducibility.

## Differentiators vs. references

- Live, streaming simulation (charts fill as trials run; edits re-run instantly).
- Vectorized columnar engine (evaluate all trials per variable at once) instead of per-trial spreadsheet recalc.
- Copula correlations, Metalog distributions, Sobol sensitivity, scenario discovery, value of information.
- Classic + ARIMA + local Chronos-Bolt Tiny forecasting with holdout-tested ensembling and backtesting; additional TSFMs follow in v1.1.
- Open optimizers (CMA-ES, NSGA-II Pareto frontier, Bayesian opt) with chance constraints.
- AI assist: natural-language model building, expert elicitation, explanations, model linting — local LLM by default.
- Version history with branches and result diffs; one-click narrative reports.
