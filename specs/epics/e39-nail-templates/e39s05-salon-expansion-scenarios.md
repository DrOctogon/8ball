# Story e39s05: nail-salon-expansion-scenarios

**type:** template · **risk:** P3 (1 BCP) · **context:** templates/, eightball-templates registry, docs

## Requirements
- Second location: ramp-up, staffing risk, rent.
- Named scenarios (base, slow ramp, technician shortage, franchise) run with common random numbers.
- Header: business question, mechanics, checks and where each number comes from (cited primary
  source with URL and year, or "illustrative assumption").
- Registered (registry, gallery, Python test), covered by crates/eightball-cli/tests/nail_templates.rs,
  listed in docs/guide/build-a-model.md.

## Verification
- `8ball validate --strict`, `8ball run --seed 7` (no warnings, headline in the stated range), template tests.
