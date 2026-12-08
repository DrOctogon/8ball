# Story e40s10: beverage-ingredient-cost-risk

**type:** template · **risk:** P2 (1 BCP; fetched public data) · **context:** templates/, templates/data, eightball-templates registry, docs

## Requirements
- Aluminium can, sugar and functional-ingredient price risk for an electrolyte drink against a
  fixed-price can contract and a sugar forward (5 × 5 grid under a CVaR floor).
- BLS PPI series used only after checking the series ID (wp.series catalogue) and every snapshot
  value against the BLS public API v1: WPU103103 (aluminum cans and can components) and WPU0253
  (refined sugar products), snapshots with `.meta.json` in templates/data, registered in DATA.
- No health or efficacy claims; everything else labelled illustrative.

## Verification
- `8ball validate --strict`, `8ball run --seed 7`, `8ball optimize --seed 7`, template tests.
