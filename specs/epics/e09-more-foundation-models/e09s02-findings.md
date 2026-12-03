# e09s02 Chronos-2-small with covariates: findings (2026-12-02)

Status: blocked: needs a pinning/hosting decision. Nothing was exported, hosted or wired in.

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

1. **Decision:** accept `OpenSTEF/chronos-2-small-onnx` despite the unrecorded upstream revision
   (we could establish parity against `ddec0131` with an oracle and record that as the
   evidence), or export it ourselves from `ddec0131` and decide where to host the file.
2. Covariate plumbing: map regressor columns (past values plus known future values) to
   `group_ids`/`future_covariates`, including how future regressor values are supplied in the
   CLI/MCP/Python/model file (today regressors are forecast by their own best method).
3. Oracle: `Chronos2Pipeline.predict` at the pinned revision with and without covariates, in
   `oracles/`, compared in a test that skips when the weights are absent (as for e09s01).
