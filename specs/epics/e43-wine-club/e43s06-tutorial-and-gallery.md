# Story e43s06: wine-club-tutorial-and-gallery

**type:** docs · **risk:** P3 (1 BCP) · **context:** docs/guide, desktop gallery, doc-example checker

## Requirements
- docs/guide/tutorial-wine-club.md, desktop first with CI-checked CLI steps: build the growth
  model, compare with winery-club-growth-ltv, find the best design, retention spend, tiers,
  acquisition mix, the Pareto trade-off of club value against members at year 5, the 5th-percentile risk
  view (`decision-table --stat percentile --p 0.05`) and value of information (`8ball voi`); each
  step with the command, its output and what it means for the owner; a closing "what to do".
- Every CLI step is a `sh run` block with `# =>` expectations (crates/eightball-cli/tests/doc_examples.rs
  checks every docs/guide page); desktop steps use the app's real labels.
- Linked from docs/guide/README.md, docs/guide/getting-started.md, tutorial-winery.md and README.md.
- Desktop gallery: the five templates fall under the existing Wine category (`winery-*`); the
  category keeps its one Tutorial link (tutorial-winery.md), which links on to the new tutorial.

## Verification
- `cargo test -p eightball-cli --test doc_examples`; `npm run build`; the gallery Playwright test
  (Wine shows 10 templates).
