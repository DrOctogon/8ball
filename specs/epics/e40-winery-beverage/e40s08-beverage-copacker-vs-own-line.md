# Story e40s08: beverage-copacker-vs-own-line

**type:** template · **risk:** P3 (1 BCP) · **context:** templates/, eightball-templates registry, docs

## Requirements
- Co-packer (MOQ per flavour run, tolling fee per can, surplus written off) against an own canning
  line (capex, resale, fixed cost, capacity, uptime, overflow back to the co-packer).
- Five-year yearly timeline; NPV saving and its certainty; break-even volume in the header.
- Header: business question, mechanics, checks, seed-7 results and where each number comes from
  (all illustrative assumptions here).
- Registered, covered by crates/eightball-cli/tests/beverage_templates.rs, Python test, listed in
  docs/guide/build-a-model.md.

## Verification
- `8ball validate --strict`, `8ball run --seed 7` (no warnings, headline in the stated range; an
  independent numpy simulation agrees), template tests.
