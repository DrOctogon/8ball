# Story e39s06: nail-reformulation-compliance

**type:** template · **risk:** P3 (1 BCP) · **context:** templates/, eightball-templates registry, docs

## Requirements
- Reformulating a gel polish to remove a restricted ingredient, motivated by the EU restriction of TPO in nail products; regulatory facts cited to EUR-Lex exactly or phrased generally.
- Reformulation cost, lab/stability testing time, delisting and sell-through risk, a decision of when to switch.
- No medical or safety claims.
- Header: business question, mechanics, checks and where each number comes from (cited primary
  source with URL and year, or "illustrative assumption").
- Registered (registry, gallery, Python test), covered by crates/eightball-cli/tests/nail_templates.rs,
  listed in docs/guide/build-a-model.md.

## Verification
- `8ball validate --strict`, `8ball run --seed 7` (no warnings, headline in the stated range), template tests.
