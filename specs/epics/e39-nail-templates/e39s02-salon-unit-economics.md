# Story e39s02: nail-salon-unit-economics

**type:** template · **risk:** P3 (1 BCP) · **context:** templates/, eightball-templates registry, docs

## Requirements
- Chairs, technician utilisation, commission vs booth-rent staffing, service mix (manicure, pedicure, gel, acrylic, nail art) with prices, durations and product cost; rent.
- Monthly profit and break-even chairs; a decision on the gel price (optimize).
- Header: business question, mechanics, checks and where each number comes from (cited primary
  source with URL and year, or "illustrative assumption").
- Registered (registry, gallery, Python test), covered by crates/eightball-cli/tests/nail_templates.rs,
  listed in docs/guide/build-a-model.md.

## Verification
- `8ball validate --strict`, `8ball run --seed 7` (no warnings, headline in the stated range), template tests.
