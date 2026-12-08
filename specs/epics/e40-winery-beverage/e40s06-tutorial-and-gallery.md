# Story e40s06: winery-tutorial-and-gallery

**type:** docs · **risk:** P3 (1 BCP) · **context:** docs/guide, desktop gallery, doc-example checker

## Requirements
- docs/guide/tutorial-winery.md, step by step, desktop first with CLI equivalents: build a small
  frost-protection model (inputs, an assumption, a formula, an output), run it, read certainty and
  percentiles, run a tornado, make the decision, then open winery-frost-yield-risk and compare.
- Every CLI step is a `sh run` block with `# =>` expectations (checked in CI by
  crates/eightball-cli/tests/doc_examples.rs); desktop steps use the app's real labels.
- Linked from docs/guide/README.md and docs/guide/getting-started.md.
- Desktop gallery: categories Wine (`winery-*`) and Beverages (`beverage-*`), each with a Tutorial
  link (tutorial-winery.md, tutorial-beverage.md) opened like the app's other guide links.

## Verification
- `cargo test -p eightball-cli --test doc_examples`; `npm run build`; the gallery Playwright test
  (category, tutorial link, axe).
