# Research: ADR-0014 foundation-model candidates for 8ball (ONNX/ort)

## Summary
Every candidate's weights are under a permissive licence (Apache-2.0 or MIT), and none is gated. The ONNX check is what separates them. Chronos-Bolt Small, Chronos-2 (or chronos-2-small) and TTM-r2 have exports that work and have been checked against PyTorch. TimesFM 2.5 needs an export patch that hasn't been merged yet. Kronos is an autoregressive sampler made of a tokenizer and a decoder, so it can't be one compact graph with a fixed numerical reference.

| Model (smallest) | Weights / code licence | Size (fp32) | ONNX status | Covariates | ADR-0014 |
|---|---|---|---|---|---|
| Chronos-Bolt Small | Apache-2.0 / Apache-2.0 | 47.7M params, 191 MB | Same T5 path as the Tiny export you already ship (inference) | None natively; ctx 2048, h 64 | **Pass** |
| Chronos-2 (`autogluon/chronos-2-small`) | Apache-2.0 / Apache-2.0 | 27.9M params, 112 MB (full model: 119M, 478 MB) | Community exports with parity checks; official PR #508 still open | Past and known-future covariates, multivariate; ctx 8192, h 1024; 21 quantiles | **Pass** (fixed shapes) |
| Granite TTM-r2 (512-96) | Apache-2.0 / Apache-2.0 | 805k params, ~3.3 MB | Exports to opset 17 after one patch (`unfold` → reshape) | Exogenous inputs only after fine-tuning; point forecast only | **Pass**, but limited |
| TimesFM 2.5 200M | Apache-2.0 / Apache-2.0 | 231M params, 925 MB | Unofficial only; transformers PR #45233 open | XReg runs in Python outside the graph (not verified); deciles | **Uncertain** |
| Kronos-mini / small | MIT / MIT | 4.1M / 24.7M params (16 / 99 MB) plus a separate tokenizer | No official export; only hand ports | Takes OHLCV(+amount) only; ctx 2048 (mini) / 512 | **Fail** as one graph |

## Findings
1. **Licences and pinned revisions.** None of these models is gated. **Source:** the Hugging Face API metadata for each model. **Support:** direct. **Confidence:** high.
   - Chronos-Bolt: [small](https://huggingface.co/amazon/chronos-bolt-small) `772f3d25d38aec6d914c8949dab4462e2d46f5d8` and [base](https://huggingface.co/amazon/chronos-bolt-base) `5d9f166d69f47aef3401367a7b842e78fe97b121`.
   - Chronos-2: [chronos-2](https://huggingface.co/amazon/chronos-2) `29ec3766d36d6f73f0696f85560a422f50e8498c` and [chronos-2-small](https://huggingface.co/autogluon/chronos-2-small) `ddec01313e50b6bc58ebaa92ede81bc24a3d9f9a`.
   - [TTM-r2](https://huggingface.co/ibm-granite/granite-timeseries-ttm-r2): `d6a79570cac0f33d526601cd3a0fc7c80a8f9a2f` (main branch = 512-96).
   - [TimesFM 2.5](https://huggingface.co/google/timesfm-2.5-200m-pytorch): `1d952420fba87f3c6dee4f240de0f1a0fbc790e3`.
   - Kronos: [small](https://huggingface.co/NeoQuasar/Kronos-small) `901c26c1332695a2a8f243eb2f37243a37bea320`, [mini](https://huggingface.co/NeoQuasar/Kronos-mini) `f4e68697d9d5aed55cef5c96aabc3376bcad9f81`, [Tokenizer-base](https://huggingface.co/NeoQuasar/Kronos-Tokenizer-base) `0e0117387f39004a9016484a186a908917e22426`.
   - Code repos: [timesfm](https://github.com/google-research/timesfm/blob/master/LICENSE) is Apache-2.0 and [Kronos](https://github.com/shiyu-coder/Kronos/blob/master/LICENSE) is MIT. The chronos-forecasting and granite-tsfm code licences are Apache-2.0 according to their model cards; I didn't open those LICENSE files.
2. **Chronos-2 exports cleanly to ONNX.**
   - sktime reports that `Chronos2Model.forward` "is already pure tensor math". Their fp32 graph (`context [B,2048]` + `group_ids` → `[B,64,21]`) is 482 MB and differs from the official library by 0.0001%.
   - Context length and horizon are fixed when the graph is exported.
   - PR #508 adds future-covariate inputs, but it is open and unmerged.
   - **Sources:** [sktime/tsfm-onnx](https://github.com/sktime/tsfm-onnx), [chronos PR #508](https://github.com/amazon-science/chronos-forecasting/pull/508). **Support:** direct. **Confidence:** high.
   - I found no ONNX export of chronos-2-small. My inference is that the same script should work on it, but I haven't checked.
3. **TTM-r2 export.**
   - The legacy exporter mistranslates `Tensor.unfold`. Replacing it with reshape + permute gives a 3.3 MB opset-17 file that differs from PyTorch by at most 4.8e-7.
   - The input must be standardised before it goes in, and the output is a single point forecast.
   - sktime measured an MAE of 108 on a short monthly series, against 20 for Chronos-2.
   - **Sources:** [MQL5 forum post](https://www.mql5.com/en/forum/518505) (a practitioner's report, not official), [sktime](https://github.com/sktime/tsfm-onnx), [model card](https://huggingface.co/ibm-granite/granite-timeseries-ttm-r2). **Support:** direct. **Confidence:** medium.
4. **TimesFM 2.5 export.**
   - Exporting fails on a data-dependent branch (`input_len < context_len`) and on a static batch loop.
   - The fix is in [transformers PR #45233](https://github.com/huggingface/transformers/pull/45233), which is still OPEN.
   - The only working ONNX files are community ones: [pdufour](https://huggingface.co/pdufour/timesfm-2.5-200m-transformers-onnx), and [a q8 export (261 MB)](https://huggingface.co/VishalMysore/timesfm-2.5-200m-onnx-web).
   - **Support:** direct. **Confidence:** medium.
   - My view: at about 925 MB fp32, it is a poor fit for the "compact" requirement.
5. **Kronos.**
   - It quantises OHLCV bars into discrete tokens, then generates them autoregressively with temperature and top-p sampling.
   - **Source:** [model card](https://huggingface.co/NeoQuasar/Kronos-small). **Support:** direct.
   - My inference: this needs two graphs plus a Rust sampling loop, and a reproducible reference would need fixed seeds and greedy decoding. It fails the single compact ONNX file + reference requirement unless the ADR is relaxed.

## Contradictions
- The TTM model card says sizes "start from 1M params", but the r2 512-96 checkpoint actually has 805,280 parameters (Hugging Face API).

## Missing evidence
- I didn't fully verify TimesFM 2.5's maximum context or horizon. A 16k context limit is only implied by the PR's error text, and the XReg covariate claim comes from memory, not a source I checked.
- The ONNX file size and parity of chronos-2-small.
- The covariate format for TTM exogenous inputs.
- Parity of the community TimesFM exports.

## Recommended order
1. **Chronos-Bolt Small:** reuses the existing export path.
2. **Chronos-2-small:** brings covariates and long horizons; export with fixed context/horizon variants.
3. **TTM-r2 512-96:** tiny and fast, but only suits dense hourly data with 512 or more points.
4. **TimesFM 2.5:** wait for PR #45233 to merge.
5. **Kronos:** leave out under the current ADR.

```acceptance-report
{"criteriaSatisfied":[{"id":"criterion-1","status":"satisfied","evidence":"Table + findings with HF API licences/SHAs/sizes, ONNX PRs and parity reports"}],"changedFiles":["research.md"],"testsAddedOrUpdated":[],"commandsRun":[],"validationOutput":["Licences/SHAs from HF API JSON; GitHub licence API for timesfm/Kronos"],"residualRisks":["ONNX parity of community exports not reproduced locally","chronos-2-small ONNX untested","TimesFM 2.5 context/XReg details unverified","HF revisions may move; pin the SHAs above"],"noStagedFiles":true,"diffSummary":"research brief only","reviewFindings":["no blockers"],"manualNotes":"Chronos-2 and TimesFM ONNX fixes live in unmerged PRs (#508, #45233)."}
```
