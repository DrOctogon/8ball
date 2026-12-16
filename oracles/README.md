# Oracles

Reference values from established libraries. Rust tests compare against the committed
JSON in `fixtures/`; Python is only needed to regenerate them.

| Script | Library | Fixture | Used by |
|---|---|---|---|
| `gen_distributions.py` | SciPy | `fixtures/distributions.json` | `eightball-model` (syntax/coverage), `eightball-stats` (M1: pdf/cdf/ppf/moments) |
| `gen_dists_e18.py` | SciPy (`johnsonsu`, `gaussian_kde`, brentq for KDE and mixture quantiles, `johnsonsu.fit`) | `fixtures/dists_e18.json` | `eightball-stats` Johnson SU, kernel density and mixtures (pdf/cdf/ppf/moments to 1e-10) and Johnson SU fitting; `eightball-model` syntax (`uv run --with scipy --with numpy python oracles/gen_dists_e18.py`) |
| `gen_arima_xreg.py` | statsmodels SARIMAX with exog (`simple_differencing=True`, `cov_type="approx"`, Nelder-Mead + BFGS polish) | `fixtures/arima_xreg.json` | `eightball-forecast` regression with ARIMA errors: likelihood, β and standard errors, forecasts given future regressors (`uv run oracles/gen_arima_xreg.py`) |
| `gen_garch.py` | arch (GARCH(1,1), constant mean, normal) | `fixtures/garch.json`, `templates/data/garch-returns.csv` | `eightball-forecast` GARCH estimator |
| `gen_risk.py` | empyrical-reloaded (VaR, CVaR), numpy (max drawdown) | `fixtures/risk.json` | `eightball-stats` tail risk |
| `gen_stats.py` | SciPy (t, rank, ANOVA, chi-square, correlation tests; Shapiro-Wilk, Levene) | `fixtures/stats.json` | `eightball-stats` inference |
| `gen_stats2.py` | SciPy (studentized range, Tukey HSD, one-sided tests), statsmodels (`multipletests` for Dunn, `OLS`, `Logit`, Breusch-Pagan) | `fixtures/stats2.json` | `eightball-stats` post-hoc comparisons, one-sided tests, OLS and logistic regression (`uv run --with scipy --with statsmodels --with numpy --with pandas python oracles/gen_stats2.py`) |
| `gen_cpg.py` | statsmodels (`OLS`, `predict`, `DescrStatsW.tconfint_mean`), pandas (month, ISO week, holiday weeks) on the synthetic sales of `scripts/gen_beauty_sales.py` | `fixtures/cpg.json` | `eightball-sim` price elasticity and promotion lift estimates (`uv run --with statsmodels --with pandas --with numpy python oracles/gen_cpg.py`) |
| `gen_chronos_bolt_small.py` | chronos-forecasting 2.3.2 (`amazon/chronos-bolt-small@772f3d25`, 64-step `predict_quantiles`) | `fixtures/chronos_bolt_small.json` | `eightball-tsfm` Small export (test skips unless installed); pass an ONNX path to also check the export |
| `export_chronos2_small.py` | chronos-forecasting 2.3.2, torch 2.15.0 (`torch.onnx` dynamo, opset 18) | the hosted `chronos-2-small-ddec0131.onnx` (not committed) | `eightball-tsfm` Chronos-2 Small registry entry; one graph whose output patch count follows the length of `future_covariates` |
| `gen_chronos2_small.py` | chronos-forecasting 2.3.2 (`autogluon/chronos-2-small@ddec0131`, `Chronos2Pipeline.predict_quantiles` with and without known-future covariates) | `fixtures/chronos2_small.json` (h = 12) | `eightball-tsfm` Chronos-2 Small (test skips unless installed); pass an ONNX path to gate the export at h = 1, 12, 64, 200, 672 (and report 1024); see `specs/epics/e09-more-foundation-models/e09s02-findings.md` |
| `gen_resample.py` | pandas (`Series.resample` with `D`, `W-*`, `MS`, `QS`, `YS`, `sum(min_count=1)`; `merge_asof(direction="backward")`) | `fixtures/resample.json` | `eightball-data` resampling and as-of joins (`uv run --with pandas --with pyyaml python oracles/gen_resample.py`) |
| `gen_excel_functions.py` | SciPy (`norm.cdf`, `norm.pdf`), numpy (`std`); lookup cases written from Excel's semantics and recalculated in LibreOffice (openpyxl + `soffice --headless --convert-to xlsx`) | `fixtures/excel_functions.json` | `eightball-formula` NORMSDIST, NORM.S.DIST, STDEV, VLOOKUP, HLOOKUP (`uv run --with scipy --with numpy --with openpyxl python oracles/gen_excel_functions.py`) |
| `gen_reconcile.py` | numpy (dense formulas; shrinkage as R `hts::shrink.estim`) | `fixtures/reconcile.json` | `eightball-forecast` reconciliation methods |
| `check_reports.py` | pypdf (PDF text extraction), openpyxl (workbook) | none: checks `8ball report --pdf --xlsx` output against `8ball run --json` on three templates | `eightball-report` PDF and workbook exports (`uv run --with pypdf --with openpyxl python oracles/check_reports.py target/debug/8ball`) |
| `gen_excel_fixtures.py` | openpyxl writes the workbooks, LibreOffice (`soffice --headless --convert-to xlsx`) recalculates them so cached values exist; `shared.xlsx` is written by hand (shared formulas) with cached values computed in the script | `crates/eightball-excel/tests/fixtures/*.xlsx` (+ `cross_sheet.ods`, `.xls`) | `eightball-excel` import tests (`uv run --with openpyxl python oracles/gen_excel_fixtures.py`) |

Regenerate:

```bash
uv run oracles/gen_distributions.py          # or any Python with scipy>=1.15
```

## Parameter conventions pinned by the fixtures

- `lognormal {mean, sd}`: arithmetic mean and standard deviation (Crystal Ball default), not log-space μ/σ.
- `beta_pert`: α = 1 + 4(mode−min)/(max−min), β = 1 + 4(max−mode)/(max−min).
- `geometric`: trials until the first success (support 1, 2, …).
- `negative_binomial`: trials until the r-th success (support r, r+1, …).
- `max_extreme` / `min_extreme`: Gumbel right / left.

The geometric and negative-binomial support conventions still need checking against the
full Crystal Ball reference, which isn't in `docs/reference/`.
