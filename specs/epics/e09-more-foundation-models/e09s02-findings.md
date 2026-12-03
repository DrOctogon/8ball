# e09s02 Chronos-2-small with covariates: findings (2026-12-02)

Status: resolved (2026-12-02). The only third-party chronos-2-small export,
`OpenSTEF/chronos-2-small-onnx`, failed the oracle gate (first section) because its graph fixes
the output at 672 steps. We exported `autogluon/chronos-2-small` @ `ddec0131` ourselves with a
dynamic output patch count, it passed the gate (second section), and it is hosted as a GitHub
release asset and wired in as `chronos-2-small`.

## Our export (2026-12-02)

`uv run oracles/export_chronos2_small.py chronos-2-small-ddec0131.onnx`: chronos-forecasting
2.3.2, torch 2.15.0 CPU, transformers 5.25.1, onnx 1.23.2, onnxscript 0.7.2, einops 0.8.2,
numpy 2.5.5, Python 3.12; `torch.onnx.export(dynamo=True)`, opset 18, fp32. Two fresh runs gave
identical bytes.

- Wrapper: `Chronos2Model.forward` reusing the model's own context patching, instance
  normalization (with arcsinh), encoder and output head, without the data-dependent checks; the
  number of output patches is `future_covariates.shape[1] / 16`, so one graph serves every
  horizon with exactly the patch count `Chronos2Pipeline.predict(h)` uses (`ceil(h / 16)`). The
  group-time mask's bool × float einsum (invalid in ONNX) is a float broadcast product with the
  same values. In PyTorch the wrapper is bit-identical to upstream (difference 0.0).
- Interface: `context` [rows, 16k ≤ 8192] raw, NaN = missing (left-pad with NaN);
  `group_ids` [rows] int64; `future_covariates` [rows, 16n], n ≤ 64, NaN = unknown (always for
  the target row) → `quantile_preds` [rows, 13, 16n] on the original scale.
- File `chronos-2-small-ddec0131.onnx`, 113,209,056 bytes, SHA-256
  `63b520deedc8e3fa0de55464dc0cd629592918d9798802b1b224998fe7ee8554`, hosted at
  `https://github.com/DrOctogon/8ball/releases/download/model-chronos-2-small-ddec0131/chronos-2-small-ddec0131.onnx`
  (prerelease `model-chronos-2-small-ddec0131`, not latest).

Gate: `uv run oracles/gen_chronos2_small.py chronos-2-small-ddec0131.onnx` (onnxruntime 1.32.0),
9 quantiles 0.1 to 0.9, max |ONNX − `predict_quantiles(h)`| / series SD, pass ≤ 1e-4:

| Case | h=1 | h=12 | h=64 | h=200 | h=672 | h=1024 (not gated) |
|---|---|---|---|---|---|---|
| seasonal (512) | 1.90e-06 | 2.86e-06 | 2.86e-06 | 3.81e-06 | 1.52e-05 | 2.48e-05 |
| short (12) | 3.37e-06 | 9.64e-06 | 4.24e-05 | 4.63e-05 | 9.06e-05 | 1.46e-04 |
| gappy (300, 4 NaN) | 1.08e-06 | 2.16e-06 | 2.16e-06 | 2.16e-06 | 5.40e-06 | 5.40e-06 |
| negative_long (3000) | 3.46e-06 | 3.46e-06 | 2.77e-06 | 3.46e-06 | 3.46e-06 | 4.15e-06 |
| one_covariate (price) | 9.01e-07 | 1.80e-06 | 3.60e-06 | 2.70e-06 | 5.40e-06 | 7.20e-06 |
| two_covariates (promo, temperature) | 9.02e-07 | 1.80e-06 | 3.61e-06 | 3.61e-06 | 4.51e-06 | 6.32e-06 |
| **worst** | **3.46e-06** | **9.64e-06** | **4.24e-05** | **4.63e-05** | **9.06e-05** | **1.46e-04** |

The residual is fp32 ONNX Runtime kernels (the same with graph optimizations off), amplified by
`sinh` on the 12-point series' long extrapolation. h = 1024 (64 patches, the model's single-pass
maximum) exceeds 1e-4 on that case, so 8ball's horizon limit is **672** (refused above;
model files fail validation). The Rust pre-processing reproduces the fixture
(`oracles/fixtures/chronos2_small.json`, h = 12) within 4.8e-6 × SD
(`eightball-tsfm` test `chronos2_small_matches_chronos_forecasting`).

Covariates: regressor columns (after their lag) are past and known-future covariates in one
group with the target. Their future values are the data rows after the last target value; a
regressor without values for the whole horizon is refused with a message naming it.

## Rejected: the OpenSTEF export (oracle gate 2026-12-02)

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

The first version of `oracles/gen_chronos2_small.py` (commit `3a76339`; chronos-forecasting 2.3.2, torch 2.15.0 CPU,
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

This led to our own export above.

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
