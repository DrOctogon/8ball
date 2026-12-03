# /// script
# requires-python = ">=3.11,<3.14"
# dependencies = ["numpy>=2.0", "torch>=2.4", "chronos-forecasting==2.3.2", "onnxruntime>=1.20"]
# ///
"""Chronos-2-small oracle: quantile forecasts from the upstream `chronos-forecasting`
Chronos2Pipeline at the pinned `autogluon/chronos-2-small` revision, with and without
known-future covariates.

Run:  uv run oracles/gen_chronos2_small.py [path/to/chronos-2-small-ddec0131.onnx]
      → oracles/fixtures/chronos2_small.json (h = 12, every case)
With an ONNX path (the interface of oracles/export_chronos2_small.py), also gates the export:
max |onnx - predict_quantiles(h)| / series SD at h in GATE_HORIZONS, pass ≤ 1e-4 up to
MAX_HORIZON (8ball's horizon limit). h = 1024 (64 patches, the model's single-pass maximum) is
reported but not gated: fp32 ONNX Runtime kernels reach 1.5e-4 x SD there on the 12-point case.
"""
import json
import math
import sys
from importlib.metadata import version
from pathlib import Path

import numpy as np
import torch
from chronos import Chronos2Pipeline

REVISION = "ddec01313e50b6bc58ebaa92ede81bc24a3d9f9a"
CONTEXT = 8192
PATCH = 16
FIXTURE_HORIZON = 12
GATE_HORIZONS = [1, 12, 64, 200, 672, 1024]
MAX_HORIZON = 672
QUANTILES = [0.1, 0.2, 0.3, 0.4, 0.5, 0.6, 0.7, 0.8, 0.9]
# 0.1..0.9 among the 13 native quantiles 0.01, 0.05, 0.1, ..., 0.9, 0.95, 0.99
NATIVE = slice(2, 11)

t = np.arange(3000, dtype=np.float64)
gappy = 50 + 5 * np.cos(np.arange(300) / 6)
gappy[[10, 11, 150, 299 - 3]] = np.nan
# Known-future covariates (past + future values up to the largest horizon): price steps,
# a weekly promotion flag, temperature.
n = 240
tt = np.arange(n + max(GATE_HORIZONS), dtype=np.float64)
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


def predict(pipeline, case, horizon):
    """Upstream `predict_quantiles(h)`: one row of 9 quantiles per future period."""
    target = case["target"]
    covariates = case.get("covariates", {})
    task = {
        "target": target,
        "past_covariates": {k: v[: len(target)] for k, v in covariates.items()},
        "future_covariates": {k: v[len(target) : len(target) + horizon] for k, v in covariates.items()},
    } if covariates else torch.tensor(target, dtype=torch.float32)
    with torch.no_grad():
        q, _ = pipeline.predict_quantiles([task], prediction_length=horizon, quantile_levels=QUANTILES)
    return q[0][0].numpy()


def onnx_predict(session, case, horizon):
    """The 8ball pre-processing: target then covariates (sorted by name) as one group,
    context left-padded with NaN to a multiple of 16, future covariates NaN-padded to
    ceil(h / 16) * 16 steps."""
    target = case["target"]
    covariates = case.get("covariates", {})
    rows = [target] + [covariates[k][: len(target)] for k in sorted(covariates)]
    context = np.array(rows, dtype=np.float32)[:, -CONTEXT:]
    context = np.pad(context, ((0, 0), (-context.shape[1] % PATCH, 0)), constant_values=np.nan)
    future = np.full((len(rows), math.ceil(horizon / PATCH) * PATCH), np.nan, dtype=np.float32)
    for i, k in enumerate(sorted(covariates), start=1):
        future[i, :horizon] = covariates[k][len(target) : len(target) + horizon]
    out = session.run(None, {
        "context": context,
        "group_ids": np.zeros(len(rows), dtype=np.int64),
        "future_covariates": future,
    })[0][0]
    return out[NATIVE, :horizon].T


pipeline = Chronos2Pipeline.from_pretrained(
    "autogluon/chronos-2-small", revision=REVISION, device_map="cpu", torch_dtype=torch.float32
)

if len(sys.argv) > 1:
    import onnxruntime as ort

    session = ort.InferenceSession(sys.argv[1], providers=["CPUExecutionProvider"])
    print("| Case | " + " | ".join(f"h={h}" for h in GATE_HORIZONS) + " |")
    print("|---|" + "---|" * len(GATE_HORIZONS))
    worst = {h: 0.0 for h in GATE_HORIZONS}
    for name, case in cases.items():
        sd = np.nanstd(case["target"])
        errors = []
        for h in GATE_HORIZONS:
            e = float(np.max(np.abs(onnx_predict(session, case, h) - predict(pipeline, case, h))) / sd)
            worst[h] = max(worst[h], e)
            errors.append(e)
        print(f"| {name} | " + " | ".join(f"{e:.2e}" for e in errors) + " |")
    print("| **worst** | " + " | ".join(f"**{worst[h]:.2e}**" for h in GATE_HORIZONS) + " |")
    passed = max(e for h, e in worst.items() if h <= MAX_HORIZON) <= 1e-4
    print("gate " + ("passed" if passed else "FAILED") + f" (max |onnx - upstream| / SD <= 1e-4 at every h <= {MAX_HORIZON})")
    if not passed:
        sys.exit(1)

reference = {}
for name, case in cases.items():
    target = case["target"]
    covariates = case.get("covariates", {})
    reference[name] = {
        "input": [None if np.isnan(v) else v for v in target.tolist()],
        # past values then FIXTURE_HORIZON known future values
        "covariates": {k: v[: len(target) + FIXTURE_HORIZON].tolist() for k, v in covariates.items()},
        "quantiles": predict(pipeline, case, FIXTURE_HORIZON).tolist(),
    }
(Path(__file__).parent / "fixtures" / "chronos2_small.json").write_text(json.dumps({
    "generator": f"chronos-forecasting {version('chronos-forecasting')}, torch {torch.__version__}",
    "model": "autogluon/chronos-2-small",
    "revision": REVISION,
    "horizon": FIXTURE_HORIZON,
    "cases": reference,
}, indent=1) + "\n")
