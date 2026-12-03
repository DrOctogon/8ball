# ADR-0014 — Covariate-aware TSFMs behind a per-model license gate

- **Status:** accepted (2026-12-03; previously proposed and deferred beyond v2 on 2026-11-02). Chronos-Bolt Small (univariate, Apache-2.0) passed the gate on 2026-12-02 (e09s01); Chronos-2 Small with known-future covariates passed on 2026-12-02 (e09s02) with our own export (dynamic output patch count, GitHub release asset); `OpenSTEF/chronos-2-small-onnx` had failed because its graph fixes 672-step output (e09s02 findings)
- **Date:** 2026-10-28

## Context

Newer foundation models (for example Chronos-2 and TimesFM 2.5) accept known-future covariates such as price, promotions, and events. Licenses vary. Prior-art documentation lists TimesFM 3.0 and PatchTST-FM as non-commercial, and Timestral checkpoints as revenue-restricted. ADR-0010 already requires compact, permissive, reproducible artifacts.

## Decision (proposed)

- Each TSFM is a registry entry that records the model and export revisions, SHA-256, size, license SPDX ID, source URL, supported inputs (univariate or future covariates), and a numerical reference case.
- A model is installable only if its weight license is on the `deny.toml` allow-list for permissive licenses. Non-permissive models are not offered, not even as an opt-in.
- Covariates use the regressor columns the regression forecaster already uses. Future values must cover the full horizon. Models that cannot use them ignore them and print a warning.
- Every TSFM must pass a numerical oracle test before it is listed.

## Open questions

- Confirm the Chronos-2 and TimesFM 2.5 licenses and whether ONNX exports exist at a reasonable size.

## Consequences

Model choices stay legally safe for commercial users and reproducible. Some state-of-the-art models will not be available.
