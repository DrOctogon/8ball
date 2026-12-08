# Story e40s09: beverage-kombucha-shelf-life

**type:** template · **risk:** P2 (1 BCP; cites a federal rule) · **context:** templates/, eightball-templates registry, docs

## Requirements
- Raw kombucha: shelf-life code against unsold-at-date write-offs, cold-chain excursions and lots
  that reach 0.5% ABV after bottling.
- The 0.5% ABV threshold cited from TTB's kombucha page (URL, access date, exact wording); only the
  business cost of a non-compliant lot is modelled (no health claims, no TTB tax or penalties).
- Grid optimization of the code with a chance requirement on withdrawn lots.
- Registered, covered by crates/eightball-cli/tests/beverage_templates.rs, Python test, listed in
  docs/guide/build-a-model.md.

## Verification
- `8ball validate --strict`, `8ball run --seed 7`, `8ball optimize --seed 7` (no warnings, headline
  in the stated range), template tests.
