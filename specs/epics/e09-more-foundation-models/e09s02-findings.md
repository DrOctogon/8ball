# e09s02 Chronos-2-small with covariates: findings (2026-12-02)

Status: blocked. The only chronos-2-small export, `OpenSTEF/chronos-2-small-onnx`, failed the
oracle gate (below) because its graph fixes the output at 672 steps. The story needs our own
export with a dynamic output patch count, which is a hosting decision. Nothing was exported,
hosted or wired in.

## Oracle gate (2026-12-02)

Decision under test: use `OpenSTEF/chronos-2-small-onnx` @ `d7743f16…`, `chronos-2-small.onnx`,
only if our own oracle shows parity with `autogluon/chronos-2-small` @ `ddec0131` (target
≤ 1e-4 × series SD).

- Download checked: 112,083,145 bytes, SHA-256
  `8aad469fc899da6163442bf8e3a7a46e832f551e1595b93a1206dbc39c1ffa0b` (matches the listing).
- Graph interface: `context` [batch, length] raw values with NaN for missing, length a multiple
  of 16 (left-pad with NaN; the exported patch reshape has no padding); `attention_mask` = observed;
  `group_ids` [batch] int64; `future_covariates` and `future_covariates_mask` [batch, 672];
  output `quantile_preds` [batch, 13, 672]. Instance normalization and arcsinh are inside the
  graph. **`num_output_patches` is traced as a constant 42 (672 steps)**: a 64-step
  `future_covariates` input fails in a Reshape node.
- Chronos-2 outputs depend on the number of output patches, because the future patches are
  tokens in the same encoder. The upstream pipeline uses `ceil(h / 16)` patches (up to 64), so
  the export reproduces `Chronos2Pipeline.predict` only for horizons 657 to 672.

`uv run oracles/gen_chronos2_small.py <onnx>` (chronos-forecasting 2.3.2, torch 2.15.0 CPU,
transformers 5.25.1, onnxruntime 1.32.0),
h = 64, 9 quantiles 0.1 to 0.9, max |ONNX − upstream| / series SD:

| Case | vs `predict(prediction_length=64)` | vs `predict(prediction_length=672)[:64]` |
|---|---|---|
| seasonal (512) | 3.82e-2 | 2.86e-6 |
| short (12) | 3.31 | 2.89e-5 |
| gappy (300, 4 NaN) | 2.01e-1 | 2.16e-6 |
| negative_long (3000) | 1.45e-1 | 2.77e-6 |
| one_covariate (price, 240 + 64 future) | 4.49e-1 | 3.60e-6 |
| two_covariates (promo, temperature) | 4.60e-1 | 3.61e-6 |
| **worst** | **3.31** | **2.89e-5** |

The weights and graph are faithful (right column, ≤ 2.9e-5 × SD, including covariates), but
at ordinary horizons the export is not the upstream forecast (left column). Rejected
alternative: always run one 672-step pass and truncate; it differs from upstream `predict(h)`
by up to 3.3 × SD, so it is not the model we would claim to ship.

Next step if resumed: export `chronos-2-small` @ `ddec0131` ourselves with a dynamic output
patch count (or one fixed-shape graph per patch count), decide where to host it, then rerun
the oracle against it (the script takes any ONNX path with this interface).

## Upstream

- `autogluon/chronos-2-small`, Apache-2.0, latest revision `ddec01313e50b6bc58ebaa92ede81bc24a3d9f9a`
  (2025-12-03), `model.safetensors` 111,749,048 bytes. Weights changed once on that date
  (`5108440c` "Add model"), so the export must match that revision.
- `amazon/chronos-2` (the ~120M base model), Apache-2.0, `29ec3766…`, 478 MB.

## Existing ONNX exports on Hugging Face

| Repo @ revision | Model | File, bytes, SHA-256 | Fit |
|---|---|---|---|
| `OpenSTEF/chronos-2-small-onnx` @ `d7743f169215d59270490bfc096bc9454821e8ef` | chronos-2-small | `chronos-2-small.onnx` (dynamic fp32) 112,083,145, `8aad469fc899da6163442bf8e3a7a46e832f551e1595b93a1206dbc39c1ffa0b` | Closest. Apache-2.0, covariate inputs (`context`, `group_ids`, `attention_mask`, `future_covariates`, `future_covariates_mask` → `quantile_preds`, 13 native quantiles). **Its card records the source revision as `unknown`**; claimed max deviation vs torch 6.5e-5. A fixed-shape `_static` variant is built for 4×5760 context / 672 horizon (energy data), not usable for us. |
| `TSFM-ai/chronos-2-onnx` @ `d999122ad90648a4f057aba78ac9e04f6c5dbb06` | chronos-2 (base) | `model.onnx` 478,551,180, `ce8cbf5c…` | Base model, not small; ~479 MB download. Same tensor-level covariate interface, parity reports included. |
| `sktime/chronos2-onnx`, `kashif/chronos-2-onnx`, `machineandfolk/…`, web variants | chronos-2 (base) or unknown | not inspected in detail | Not small. |

No fixed-shape chronos-2-small export with a pinned upstream revision exists.

## What s02 still needs

1. **Decision:** where to host our own `ddec0131` export with a dynamic output patch count
   (the OpenSTEF export was tested and rejected, see the gate above).
2. Covariate plumbing: map regressor columns (past values plus known future values) to
   `group_ids`/`future_covariates`, including how future regressor values are supplied in the
   CLI/MCP/Python/model file (today regressors are forecast by their own best method).
3. Oracle: `oracles/gen_chronos2_small.py` covers the upstream side (with and without
   covariates); it still needs a fixture and a Rust test that skips when the weights are absent
   (as for e09s01) once an export passes.
