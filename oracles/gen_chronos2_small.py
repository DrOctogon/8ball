# /// script
# requires-python = ">=3.11,<3.14"
# dependencies = ["numpy>=2.0", "torch>=2.4", "chronos-forecasting==2.3.2", "onnxruntime>=1.20"]
# ///
"""Chronos-2-small oracle: quantile forecasts from the upstream `chronos-forecasting`
Chronos2Pipeline at the pinned `autogluon/chronos-2-small` revision, with and without
known-future covariates.

Run:  uv run oracles/gen_chronos2_small.py path/to/chronos-2-small.onnx
Reports the export's max absolute error / series SD against `predict(prediction_length=HORIZON)`
and against a full 672-step (42-patch) pass truncated to HORIZON, the only patch count the
OpenSTEF export's graph supports. Gate evidence only (e09s02-findings.md); writes no fixture.
"""
import sys

import numpy as np
import onnxruntime as ort
import torch
from chronos import Chronos2Pipeline

REVISION = "ddec01313e50b6bc58ebaa92ede81bc24a3d9f9a"
HORIZON = 64
EXPORT_HORIZON = 672
QUANTILES = [0.1, 0.2, 0.3, 0.4, 0.5, 0.6, 0.7, 0.8, 0.9]

t = np.arange(3000, dtype=np.float64)
gappy = 50 + 5 * np.cos(np.arange(300) / 6)
gappy[[10, 11, 150, 299 - 3]] = np.nan
# Known-future covariates (past + future values): price steps, a weekly promotion flag, temperature.
n = 240
tt = np.arange(n + HORIZON, dtype=np.float64)
price = 10 + 2 * ((tt // 30) % 3)
promo = ((tt % 7) == 5).astype(np.float64)
temperature = 15 + 8 * np.sin(2 * np.pi * tt / 52)
demand = 200 - 6 * price[:n] + 40 * promo[:n] + 0.05 * tt[:n]
cases = {
    "seasonal": {"target": (100 + 0.1 * t[:512] + 10 * np.sin(t[:512] / 8))},
    "short": {"target": np.array([3.0, 5.0, 4.0, 6.0, 5.0, 7.0, 6.0, 8.0, 7.0, 9.0, 8.0, 10.0])},
    "gappy": {"target": gappy},
    "negative_long": {"target": (-20 + 3 * np.sin(t / 12) - 0.002 * t)},
    "one_covariate": {"target": demand, "covariates": {"price": price}},
    "two_covariates": {
        "target": demand + 0.5 * temperature[:n],
        "covariates": {"promo": promo, "temperature": temperature},
    },
}


def task(case, horizon):
    """Chronos2Pipeline dict input; covariate future values beyond HORIZON are unknown (NaN)."""
    target = case["target"]
    covariates = case.get("covariates", {})
    if not covariates:
        return torch.tensor(target, dtype=torch.float32)
    future = {}
    for key, values in covariates.items():
        f = np.full(horizon, np.nan)
        f[:HORIZON] = values[len(target) : len(target) + HORIZON]
        future[key] = f
    return {
        "target": target,
        "past_covariates": {k: v[: len(target)] for k, v in covariates.items()},
        "future_covariates": future,
    }


def predict(pipeline, case, horizon):
    with torch.no_grad():
        q, _ = pipeline.predict_quantiles([task(case, horizon)], prediction_length=horizon, quantile_levels=QUANTILES)
    # [1 target, horizon, 9] -> one row of 9 quantiles per future period
    return q[0][0, :HORIZON].numpy()


pipeline = Chronos2Pipeline.from_pretrained(
    "autogluon/chronos-2-small", revision=REVISION, device_map="cpu", torch_dtype=torch.float32
)
session = ort.InferenceSession(sys.argv[1], providers=["CPUExecutionProvider"])
worst = {"pipeline": 0.0, "full_pass": 0.0}
for name, case in cases.items():
    target = case["target"]
    covariates = case.get("covariates", {})
    rows = [target] + [covariates[k][: len(target)] for k in sorted(covariates)]
    context = np.array(rows, dtype=np.float32)
    # the export's patch reshape needs a multiple of 16; upstream left-pads with NaN
    context = np.pad(context, ((0, 0), (-len(target) % 16, 0)), constant_values=np.nan)
    future = np.full((len(rows), EXPORT_HORIZON), np.nan, dtype=np.float32)
    for i, k in enumerate(sorted(covariates), start=1):
        future[i, :HORIZON] = covariates[k][len(target) : len(target) + HORIZON]
    out = session.run(None, {
        "context": context,
        "group_ids": np.zeros(len(rows), dtype=np.int64),
        "attention_mask": (~np.isnan(context)).astype(np.float32),
        "future_covariates": np.nan_to_num(future),
        "future_covariates_mask": (~np.isnan(future)).astype(np.float32),
    })[0][0]
    # 13 native quantiles; 0.1..0.9 are indices 2..10
    actual = out[2:11, :HORIZON].T
    sd = np.nanstd(target)
    e_pipeline = float(np.max(np.abs(actual - predict(pipeline, case, HORIZON))) / sd)
    e_full = float(np.max(np.abs(actual - predict(pipeline, case, EXPORT_HORIZON))) / sd)
    worst["pipeline"] = max(worst["pipeline"], e_pipeline)
    worst["full_pass"] = max(worst["full_pass"], e_full)
    print(f"{name}: max |onnx - predict(h={HORIZON})| / sd = {e_pipeline:.2e}; "
          f"max |onnx - predict(h={EXPORT_HORIZON})[:{HORIZON}]| / sd = {e_full:.2e}")
print(f"worst vs predict(h={HORIZON}) {worst['pipeline']:.2e}; worst vs 42-patch pass {worst['full_pass']:.2e}")

