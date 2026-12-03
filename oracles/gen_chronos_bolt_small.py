# /// script
# requires-python = ">=3.11,<3.14"
# dependencies = ["numpy>=2.0", "torch>=2.4", "chronos-forecasting==2.3.2", "onnxruntime>=1.20"]
# ///
"""Chronos-Bolt Small oracle: quantile forecasts from the upstream `chronos-forecasting`
pipeline at the pinned `amazon/chronos-bolt-small` revision, one 64-step pass per case.

Run:  uv run oracles/gen_chronos_bolt_small.py [path/to/model.onnx]
      → oracles/fixtures/chronos_bolt_small.json
With an ONNX path, also reports the export's max absolute error against the reference.
"""
import json
import sys
from pathlib import Path

from importlib.metadata import version

import numpy as np
import torch
from chronos import ChronosBoltPipeline

REVISION = "772f3d25d38aec6d914c8949dab4462e2d46f5d8"
CONTEXT = 2048
HORIZON = 64

t = np.arange(3000, dtype=np.float64)
gappy = 50 + 5 * np.cos(np.arange(300) / 6)
gappy[[10, 11, 150, 299 - 3]] = np.nan
cases = {
    "seasonal": (100 + 0.1 * t[:512] + 10 * np.sin(t[:512] / 8)).tolist(),
    "short": [3.0, 5.0, 4.0, 6.0, 5.0, 7.0, 6.0, 8.0, 7.0, 9.0, 8.0, 10.0],
    "gappy": gappy.tolist(),
    "negative_long": (-20 + 3 * np.sin(t / 12) - 0.002 * t).tolist(),
}

pipeline = ChronosBoltPipeline.from_pretrained(
    "amazon/chronos-bolt-small", revision=REVISION, device_map="cpu", torch_dtype=torch.float32
)
reference = {}
for name, values in cases.items():
    with torch.no_grad():
        q, _ = pipeline.predict_quantiles(
            torch.tensor(values, dtype=torch.float32),
            prediction_length=HORIZON,
            quantile_levels=[0.1, 0.2, 0.3, 0.4, 0.5, 0.6, 0.7, 0.8, 0.9],
        )
    # [1, horizon, 9] -> one row of 9 quantiles per future period
    reference[name] = {"input": [None if np.isnan(v) else v for v in values], "quantiles": q[0].tolist()}

if len(sys.argv) > 1:
    import onnxruntime as ort

    session = ort.InferenceSession(sys.argv[1], providers=["CPUExecutionProvider"])
    worst = 0.0
    for name, case in reference.items():
        x = np.array([np.nan if v is None else v for v in case["input"]], dtype=np.float64)[-CONTEXT:]
        observed = ~np.isnan(x)
        loc = x[observed].mean()
        scale = x[observed].std() or 1e-5
        context = np.zeros(CONTEXT, dtype=np.float32)
        mask = np.zeros(CONTEXT, dtype=np.float32)
        context[CONTEXT - len(x):] = np.where(observed, (x - loc) / scale, 0.0)
        mask[CONTEXT - len(x):] = observed
        out = session.run(None, {"context": context[None], "mask": mask[None]})[0][0]
        actual = out.T * scale + loc
        err = float(np.max(np.abs(actual - np.array(case["quantiles"]))) / np.nanstd(x))
        worst = max(worst, err)
        print(f"{name}: max |onnx - upstream| / sd = {err:.2e}")
    print(f"worst {worst:.2e}")

root = Path(__file__).parent
(root / "fixtures" / "chronos_bolt_small.json").write_text(json.dumps({
    "generator": f"chronos-forecasting {version('chronos-forecasting')}, torch {torch.__version__}",
    "model": "amazon/chronos-bolt-small",
    "revision": REVISION,
    "horizon": HORIZON,
    "cases": reference,
}, indent=1) + "\n")
