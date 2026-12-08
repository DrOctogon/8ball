# Story e39s03: nail-press-on-dtc-subscription

**type:** template · **risk:** P3 (1 BCP) · **context:** templates/, eightball-templates registry, docs

## Requirements
- CAC, trial-to-subscriber conversion, monthly churn, returns from sizing fit.
- Per-period (24-month) timeline: subscriber cohort and cohort value.
- Header: business question, mechanics, checks and where each number comes from (cited primary
  source with URL and year, or "illustrative assumption").
- Registered (registry, gallery, Python test), covered by crates/eightball-cli/tests/nail_templates.rs,
  listed in docs/guide/build-a-model.md.

## Verification
- `8ball validate --strict`, `8ball run --seed 7` (no warnings, headline in the stated range), template tests.
