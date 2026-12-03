# Oracles

Reference values from established libraries. Rust tests compare against the committed
JSON in `fixtures/`; Python is only needed to regenerate them.

| Script | Library | Fixture | Used by |
|---|---|---|---|
| `gen_distributions.py` | SciPy | `fixtures/distributions.json` | `eightball-model` (syntax/coverage), `eightball-stats` (M1: pdf/cdf/ppf/moments) |
| `gen_garch.py` | arch (GARCH(1,1), constant mean, normal) | `fixtures/garch.json`, `templates/data/garch-returns.csv` | `eightball-forecast` GARCH estimator |
| `gen_risk.py` | empyrical-reloaded (VaR, CVaR), numpy (max drawdown) | `fixtures/risk.json` | `eightball-stats` tail risk |
| `gen_stats.py` | SciPy (t, rank, ANOVA, chi-square, correlation tests; Shapiro-Wilk, Levene) | `fixtures/stats.json` | `eightball-stats` inference |
| `gen_chronos_bolt_small.py` | chronos-forecasting 2.3.2 (`amazon/chronos-bolt-small@772f3d25`, 64-step `predict_quantiles`) | `fixtures/chronos_bolt_small.json` | `eightball-tsfm` Small export (test skips unless installed); pass an ONNX path to also check the export |
| `gen_chronos2_small.py` | chronos-forecasting 2.3.2 (`autogluon/chronos-2-small@ddec0131`, `Chronos2Pipeline.predict_quantiles` with and without known-future covariates) | none (gate evidence) | e09s02 gate: compares an ONNX export against upstream at h=64 and at the export's fixed 672 steps; see `specs/epics/e09-more-foundation-models/e09s02-findings.md` |
| `gen_reconcile.py` | numpy (dense formulas; shrinkage as R `hts::shrink.estim`) | `fixtures/reconcile.json` | `eightball-forecast` reconciliation methods |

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
