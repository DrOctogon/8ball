# Story e40s11: beverage-dtc-subscription

**type:** template · **risk:** P3 (1 BCP) · **context:** templates/, eightball-templates registry, docs

## Requirements
- DTC monthly case subscription: CAC, conversion, churn, shipping cost per case and transit
  damage, cohort value over 24 months against CAC; per-period (monthly) timeline.
- No health or efficacy claims; every number illustrative and labelled so.
- Registered, covered by crates/eightball-cli/tests/beverage_templates.rs, Python test, listed in
  docs/guide/build-a-model.md.

## Verification
- `8ball validate --strict`, `8ball run --seed 7` (no warnings, headline in the stated range),
  template tests.
