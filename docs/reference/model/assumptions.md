# `assumptions`

Uncertain inputs. Each assumption has exactly one source: a distribution (`dist`), a forecast (`from_forecast`), an estimate (`from_estimate`) or a price path (`process`).

## Fields

A map from a name to an entry of the form below.

| Field | Type | Required / default | Meaning |
|---|---|---|---|
| `label` | string | optional |  |
| `dist` | `Distribution` (nullable) | optional |  |
| `truncate` | `Bounds` (nullable) | optional |  |
| `from_forecast` | `FromForecast` (nullable) | optional |  |
| `from_estimate` | `FromEstimate` (nullable) | optional | A coefficient of an `estimates` entry, drawn from its sampling distribution. |
| `per_period` | boolean | optional | With a timeline: draw independently in every period (default: one draw per trial). |
| `process` | `Process` (nullable) | optional | A path over the timeline (one step per period). |

### `Distribution`

- `normal`: `mean`, `sd`
- `triangular`: `min`, `mode`, `max`
- `uniform`: `min`, `max`
- `lognormal`: `mean`, `sd` — Parameterized by the arithmetic mean and standard deviation (Crystal Ball default).
- `beta`: `alpha`, `beta`, `min`, `max`
- `beta_pert`: `min`, `mode`, `max`
- `gamma`: `shape`, `scale`, `location`
- `weibull`: `shape`, `scale`, `location`
- `exponential`: `rate`
- `logistic`: `mean`, `scale`
- `student_t`: `midpoint`, `scale`, `dof`
- `pareto`: `location`, `shape`
- `max_extreme`: `mode`, `scale` — Gumbel (largest extreme value).
- `min_extreme`: `mode`, `scale` — Gumbel (smallest extreme value).
- `johnson_su`: `gamma`, `delta`, `xi`, `lambda` — Johnson SU (unbounded): `gamma + delta·asinh((x − xi)/lambda)` is standard normal. Same parameters as SciPy's `johnsonsu(a=gamma, b=delta, loc=xi, scale=lambda)`.
- `kde`: `data`, `values`, `bandwidth` — Gaussian kernel density over observed values: the `value` column of a `data` entry (after its `resample`) or literal `values` (exactly one of the two).
- `metalog`: `quantiles`, `lower`, `upper`, `terms` — Metalog fitted through quantile pairs `[p, x]` (used by expert elicitation).
- `binomial`: `p`, `trials`
- `poisson`: `rate`
- `geometric`: `p`
- `hypergeometric`: `successes`, `draws`, `population`
- `negative_binomial`: `p`, `successes`
- `uniform_discrete`: `min`, `max`
- `yes_no`: `p`
- `mixture`: `components` — Weighted mixture: a draw comes from component i with probability weight_i / Σ weights. Components are any non-mixture distribution (parameters may be expressions).
- `custom`: `entries` — Mixture of weighted discrete values and continuous/discrete ranges.

### `Bounds`

| Field | Type | Required / default | Meaning |
|---|---|---|---|
| `min` | number | optional |  |
| `max` | number | optional |  |

### `FromForecast`

| Field | Type | Required / default | Meaning |
|---|---|---|---|
| `forecast` | string | required |  |
| `aggregate` | `sum` \| `mean` \| `last` \| `period` | default `"sum"` |  |
| `period` | integer ≥ 0 | optional | 1-based period when `aggregate` is `period`. |

### `FromEstimate`

`{estimate, parameter, dist}`: the estimate's `parameter` (`elasticity` or a coefficient term of an elasticity estimate; `average_lift` or `average_dip` of a lift estimate) as Normal(estimate, standard error) or Student t(estimate, standard error, residual df).

| Field | Type | Required / default | Meaning |
|---|---|---|---|
| `estimate` | string | required |  |
| `parameter` | string | required |  |
| `dist` | `normal` \| `t` | default `"normal"` |  |

### `Process`

A stochastic process. Parameters are per period; one period is one step.

- `gbm`: `start`, `drift`, `volatility` — Geometric Brownian motion: E[x_t] = start · e^(drift·t).
- `mean_reverting`: `start`, `mean`, `speed`, `volatility` — Ornstein–Uhlenbeck (exact transition): reverts to `mean` at rate `speed` per period.
- `jump_diffusion`: `start`, `drift`, `volatility`, `jump_rate`, `jump_mean`, `jump_sd` — Merton jump diffusion: GBM plus Poisson(`jump_rate`) jumps in the log, each Normal(`jump_mean`, `jump_sd`); drift is compensated so E[x_t] = start · e^(drift·t).

## Validation codes

| Code | Meaning |
|---|---|
| `E005` | A distribution or process parameter is invalid (for example `sd` ≤ 0). |
| `E006` | None or more than one of `dist`, `from_forecast`, `from_estimate`, `process`; `truncate` on a process. |
| `E007` | `truncate` with `min` ≥ `max`. |
| `E012` | Unknown forecast or estimate, a `period` outside the horizon, a parameter the estimate does not offer, or an unknown data entry of a kernel density. |
| `E014` | `per_period` or `process` without a timeline. |
| `W002` | `truncate` has neither `min` nor `max`. |
| `W013` | A kernel density over more than 5,000 values. |
| `W101` | The assumption is not used, or does not affect any output. |
| `W104` | A symmetric distribution for a positive quantity can go negative. |
| `W105` | Infinite variance (Student's t with ≤ 2 degrees of freedom, Pareto with shape ≤ 2). |
| `E026` | In `scenarios`: an override of a name that is not an assumption. |

## Example

```yaml
schema: 8ball/v0
name: Assumptions example
assumptions:
  units: { dist: { type: normal, mean: 1000, sd: 100 }, truncate: { min: 0 } }
  cost: { dist: { type: triangular, min: 4, mode: 5, max: 7 } }
formulas:
  total_cost: units * cost
outputs:
  total_cost: {}
```

See also: [distributions](../../guide/build-a-model.md#johnson-su-kernel-density-and-mixtures), [forecast-backed assumptions](../../../specs/tech-architecture/model-format.md#forecast-backed-assumption), [estimate-backed assumptions](../../../specs/tech-architecture/model-format.md#estimate-backed-assumptions-estimates-and-from_estimate), [process assumptions](../../../specs/tech-architecture/model-format.md#process-assumptions-process).
