# /// script
# requires-python = ">=3.11,<3.14"
# dependencies = ["numpy>=2.0", "torch>=2.4", "chronos-forecasting==2.3.2", "onnx>=1.17", "onnxscript", "onnxruntime>=1.20"]
# ///
"""Export autogluon/chronos-2-small @ ddec0131 to one fp32 ONNX graph with a dynamic number of
output patches (e09s02).

Run:  uv run oracles/export_chronos2_small.py chronos-2-small-ddec0131.onnx
Exported with chronos-forecasting 2.3.2, torch 2.15.0 (CPU), transformers 5.25.1, onnx 1.23.2,
onnxscript 0.7.2, einops 0.8.2, numpy 2.5.5, onnxruntime 1.32.0, Python 3.12 (torch.onnx.export, dynamo, opset 18).

Graph interface (one row per series of a task: the target first, then its covariates):
- `context` [rows, length] float32, raw values, NaN = missing. `length` is a multiple of 16, at
  most 8192; left-pad with NaN (as the upstream patcher does).
- `group_ids` [rows] int64: rows with the same id are one task (target plus covariates).
- `future_covariates` [rows, horizon] float32, `horizon` a multiple of 16 (16 to 1024), NaN =
  unknown (always for the target row). Its length sets the number of output patches,
  horizon / 16, which is what `Chronos2Pipeline.predict(h)` uses for h = ceil(h / 16) * 16.
- output `quantile_preds` [rows, 13, horizon] on the original scale, the 13 native quantiles
  0.01, 0.05, 0.1, 0.2, ..., 0.9, 0.95, 0.99.
Instance normalization, arcsinh and the [REG] token are inside the graph, as in `Chronos2Model.forward`.
"""
import sys

import torch
from chronos import Chronos2Pipeline
from chronos.chronos2.model import Chronos2Encoder

REVISION = "ddec01313e50b6bc58ebaa92ede81bc24a3d9f9a"


class Chronos2Export(torch.nn.Module):
    """`Chronos2Model.forward` without the data-dependent checks, with the output patch count
    taken from the length of `future_covariates`."""

    def __init__(self, model):
        super().__init__()
        self.model = model

    def forward(self, context, group_ids, future_covariates):
        m = self.model
        patch = m.chronos_config.output_patch_size
        rows, horizon = future_covariates.shape
        patched_context, attention_mask, loc_scale = m._prepare_patched_context(context)
        embeds = m.input_patch_embedding(patched_context)
        reg = m.shared.weight[m.config.reg_token_id].expand(rows, 1, -1)
        # same as Chronos2Model._prepare_patched_future when future_covariates_mask is None
        future_mask = (~torch.isnan(future_covariates)).to(torch.float32)
        future, _ = m.instance_norm(future_covariates, loc_scale)
        future = torch.where(future_mask > 0.0, future, 0.0).reshape(rows, -1, patch)
        future_mask = future_mask.reshape(rows, -1, patch)
        time = torch.arange(horizon, dtype=torch.float32) / m.chronos_config.time_encoding_scale
        time = time.reshape(1, -1, patch).expand(rows, -1, -1)
        future_embeds = m.input_patch_embedding(torch.cat([time, future, future_mask], dim=-1))
        num_output_patches = future_embeds.shape[1]
        hidden = m.encoder(
            inputs_embeds=torch.cat([embeds, reg, future_embeds], dim=-2),
            group_ids=group_ids,
            attention_mask=torch.cat(
                [attention_mask.to(torch.float32), torch.ones(rows, 1 + num_output_patches)], dim=-1
            ),
        ).last_hidden_state
        preds = m.output_patch_embedding(hidden[:, -num_output_patches:])
        # (rows, n, q * p) -> (rows, q, n * p)
        preds = preds.reshape(rows, num_output_patches, m.num_quantiles, patch).permute(0, 2, 1, 3)
        preds = preds.reshape(rows, m.num_quantiles, horizon)
        return m.instance_norm.inverse(preds, (loc_scale[0].unsqueeze(-1), loc_scale[1].unsqueeze(-1)))


def group_time_mask(group_ids, attention_mask, floating_type):
    """`Chronos2Encoder._construct_and_invert_group_time_mask` with the bool x float einsum
    (invalid in ONNX) written as a float broadcast product; same values."""
    group_mask = (group_ids[:, None] == group_ids[None, :]).to(attention_mask.dtype)
    mask = group_mask[:, :, None] * attention_mask[None, :, :]  # (q, b, t)
    mask = mask.permute(2, 0, 1).unsqueeze(1)  # (t, 1, q, b)
    return (1.0 - mask) * torch.finfo(attention_mask.dtype).min


if __name__ == "__main__":
    Chronos2Encoder._construct_and_invert_group_time_mask = staticmethod(group_time_mask)
    pipeline = Chronos2Pipeline.from_pretrained(
        "autogluon/chronos-2-small", revision=REVISION, device_map="cpu", torch_dtype=torch.float32
    )
    model = pipeline.model.eval()
    wrapper = Chronos2Export(model).eval()
    rows, context_patches, output_patches = torch.export.Dim("rows", min=1, max=1024), torch.export.Dim(
        "context_patches", min=1, max=512
    ), torch.export.Dim("output_patches", min=1, max=64)
    example = (
        torch.randn(3, 256),
        torch.zeros(3, dtype=torch.int64),
        torch.full((3, 64), float("nan")),
    )
    with torch.no_grad():
        program = torch.onnx.export(
            wrapper,
            example,
            input_names=["context", "group_ids", "future_covariates"],
            output_names=["quantile_preds"],
            dynamic_shapes=(
                {0: rows, 1: 16 * context_patches},
                {0: rows},
                {0: rows, 1: 16 * output_patches},
            ),
            opset_version=18,
            dynamo=True,
            external_data=False,
        )
    program.save(sys.argv[1], external_data=False)
    print(f"wrote {sys.argv[1]}")
