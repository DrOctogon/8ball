# Feature Parity Matrix

Legend — **Plan**: `P` = parity (match), `I` = improve beyond reference, `N` = new (not in reference), `D` = deferred (post-v1), `X` = skip.
**Src**: `CBT` = crystal_ball_tutorials.pdf, `CB73` = MonteCarloSimulationinCrystal_Ball_7.3_UK.pdf, `CBP` = CBPUG.pdf / cb_predictor_user.pdf, `SPB` = SPSS Brief Guide, `SPC` = SPSS Core Guide, `CB*` = full Crystal Ball product feature not detailed in the supplied guides (from general product knowledge; verify).
**M**: target milestone (see `specs/release-plan.md`).

## 1. Monte Carlo simulation (Crystal Ball)

| Feature | Src | Plan | 8ball approach | M |
|---|---|---|---|---|
| Define assumption on a cell via Distribution Gallery | CBT, CB73 | I | Gallery with live preview, fit-from-data, elicitation, search; also in model file | M1/M2 |
| Distributions: Normal, Triangular, Uniform, Lognormal, Beta, BetaPERT, Gamma, Weibull, Exponential, Logistic, Student t, Pareto, Max/Min Extreme, Binomial, Poisson, Geometric, Hypergeometric, Negative Binomial, Discrete Uniform, Yes-No, Custom | CBT, CB73, CB* | P | Rust impls; tested vs SciPy | M1 |
| Truncation of any distribution | CB* | P | Generic truncation wrapper (inverse-CDF) | M1 |
| Extra distributions: Metalog, Johnson SU, Kumaraswamy, empirical/KDE, mixtures | — | N | Metalog is key for elicitation | M1/M5 |
| Define forecast (output) cells | CBT, CB73 | P | `outputs:` in model; any formula node | M1 |
| Define decision variables | CBT | P | `decisions:` (continuous, discrete, categorical) | M4 |
| Sampling: Monte Carlo and Latin Hypercube, initial seed | CBT | P | Plus Sobol QMC; counter-based Philox RNG | M1 |
| Run / Stop / Reset / Single-step | CBT | I | Streaming run; step shows one trial's values in grid | M2 |
| Precision control (stop when confidence interval tight) | CB* | P | Per-output CI targets on mean/std/percentile | M1 |
| Forecast chart with certainty grabbers & certainty level | CBT | I | Draggable range, typed bounds, linked brushing | M2 |
| Percentile markers / statistics view | CBT | P | Stats panel + quantile table | M2 |
| Process capability metrics (LSL/USL/Target, Cp, Cpk, Pp, Ppk, Z, PPM) | CBT | P | Per-output spec limits | M1 |
| Sensitivity chart (rank correlation / contribution to variance) | CBT | I | Rank corr + contribution + **Sobol indices** | M1/M2 |
| Tornado & spider charts | CB* | P | One-at-a-time sweep tool | M2 |
| Overlay, trend, scatter charts | CB* | P | ECharts, linked selections | M2 |
| Correlation between assumptions (rank correlation matrix) | CB* | I | Iman-Conover rank corr + **Gaussian/t/Clayton copulas**; PSD repair | M1 |
| Distribution fitting (batch fit, goodness-of-fit: AD, KS, χ²) | CB* | I | Plus AIC/BIC ranking, explanation | M1 |
| Bootstrap tool | CB* | P | Bootstrap of stats from data/results | M5 |
| Decision table / scenario analysis / 2D simulation tools | CB* | P | 2D = uncertainty vs variability loops | D (v1.x) |
| Reports & data extraction | CBT | I | HTML/PDF narrative report; Parquet/CSV extract; run receipt | M2/M5 |
| Scenario discovery (PRIM), value of information (EVPI/EVSI) | — | N | | M5 |
| Example models (Futura Apartments, Vision Research, Process Quality, Packaging Pump) | CBT | P | Re-authored templates; double as parity tests | M6 |

## 2. Optimization (OptQuest equivalent)

| Feature | Src | Plan | 8ball approach | M |
|---|---|---|---|---|
| Objectives on forecast statistics (mean, percentile, std…) | CBT | P | `optimize:` block | M4 |
| Constraints on decision variables | CBT | P | Linear + general | M4 |
| Requirements on forecast stats (e.g. P(cost>X) < 5%) | CBT | P | Chance constraints | M4 |
| OptQuest scatter search/tabu metaheuristic | CBT | I | **CMA-ES**, **NSGA-II** (multi-objective Pareto), **Bayesian opt** for expensive models; common random numbers across candidates | M4 |
| Efficient frontier | CB* | I | Interactive Pareto frontier chart | M4 |
| Solution log / best solution | CBT | P | Streaming solution table; apply-to-model | M4 |

## 3. Forecasting (Crystal Ball Predictor)

| Feature | Src | Plan | 8ball approach | M |
|---|---|---|---|---|
| Wizard: input data → data attributes → methods → options | CBP | I | Panel workflow; also `forecast:` block in model | M3 |
| Data attributes: periodicity, seasonality detection (autocorrelation, Ljung-Box) | CBP | P | ACF/PACF plots, auto-detect | M3 |
| Data screening: outliers (mean/std, MAD, median/IQD), fill missing | CBP | P | | M3 |
| Events (holidays/promotions) | CBP | P | Event regressors / adjustments | M3 |
| Classic non-seasonal: single/double moving average, single/double exponential smoothing | CBP | P | | M3 |
| Classic seasonal: additive/multiplicative, Holt-Winters additive/multiplicative, damped trend | CBP | P | ETS family | M3 |
| ARIMA/SARIMA automatic selection; custom models; selection criterion (AIC/BIC/…) | CBP | P | Tested vs statsmodels/statsforecast | M3 |
| Multiple linear regression, standard & stepwise (forward, iterative), lags | CBP | P | | M3 |
| Error measures (RMSE, MAD, MAPE), Theil's U, Durbin-Watson | CBP | I | Plus CRPS, pinball, MASE | M3 |
| Validation: simple lead, weighted lead, holdout | CBP | I | Plus rolling-origin backtesting | M3 |
| Prediction intervals | CBP | P | Analytic + simulated | M3 |
| Results window: methods table, best method, charts | CBP | I | Interactive comparison | M3 |
| Paste / extract results, reports | CBP | I | Parquet/CSV/model outputs | M3 |
| Use forecast as simulation assumption | CBP, CB* | I | Stochastic forecast paths feed Monte Carlo | M3 |
| Hierarchical/multi-series batch forecasting | CBP | P | Many series at once, parallel | M3 |
| Local TSFM (Chronos-Bolt Tiny) + classical ensembling | — | Y | Pinned/checksummed ONNX via `ort`; TimesFM/Granite deferred by ADR-0010 | M5 |

## 4. Data & reproducibility (SPSS-inspired, v1 subset)

| Feature | Src | Plan | 8ball approach | M |
|---|---|---|---|---|
| Read CSV/TSV/Excel/text data | SPB, SPC | P | DuckDB + calamine: CSV, TSV, XLSX, ODS, JSON, Parquet, Arrow, SQLite, DuckDB | M3 |
| SPSS `.sav` / `.sps` compatibility | SPC | X | User decision: not required | — |
| Data editor with variable metadata (labels, measure level) | SPB, SPC | I | Typed columns + labels in data view | M3 |
| Transformations (compute, recode, sort, select cases) | SPB, SPC | I | DuckDB SQL + guided transforms | M3/M5 |
| Command syntax for reproducibility | SPB, SPC | I | Model-as-text + CLI + Python API | M0/M5 |
| Output viewer, pivot tables, OMS export | SPB, SPC | I | Results views + structured JSON/Parquet outputs | M2 |
| Production jobs / scripting | SPC | I | CLI batch runs, Python package | M5 |
| Encrypted files | SPC | D | | post-v1 |
| Descriptive stats, frequencies, explore | SPB | P | Data profile panel (lightweight) | M3 |
| Inferential statistics (t-tests, ANOVA, GLM, etc.) | SPSS modules | D | User scope: post-v1 | post-v1 |

## 5. Cross-cutting (new)

| Feature | Plan | M |
|---|---|---|
| Model-as-text (`.8ball.yaml`) with JSON Schema; grid ↔ code split view | N | M0/M2 |
| Run receipts; bit-identical replay | N | M1 |
| Version history, branches, result diffs | N | M2 |
| Model linter (circular refs, unused assumptions, implausible tails, missing correlations) | N | M2/M5 |
| CLI + MCP server + Python package (PyO3) | N | M1/M5 |
| AI assist: NL model builder, elicitation, explain results, AI review | N | M5 |
| Data connectors (FRED, World Bank, SEC EDGAR, Alpha Vantage/Polygon/Tiingo BYO-key) | N | M5 |
| Keyboard-first UI, command palette, dark/light | N | M2 |
| Realtime collaboration | D | v2 (LAN P2P via Yjs/WebRTC) |
| R package, Excel add-in | D | post-v1 |
