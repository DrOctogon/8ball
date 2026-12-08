# Story e40s02: winery-barrel-aging-cash

**type:** template · **risk:** P3 (1 BCP) · **context:** templates/, eightball-templates registry, docs, desktop gallery

## Requirements
- Three vintages in barrel: grape, barrel and cellar costs paid as incurred, release month as a decision; inventory at cost and cumulative cash on a monthly timeline; release earlier vs later.
- Header: business question, mechanics, seed-7 results, and where each number comes from (a primary
  source the author opened, with URL and access date, or "illustrative assumption").
- US market: TTB federal excise and three-tier distribution where relevant; currency and tax rates
  are inputs. No health claims.
- Registered (registry, gallery under Wine, Python test), covered by
  crates/eightball-cli/tests/winery_templates.rs, listed in docs/guide/build-a-model.md.

## Verification
- `8ball validate --strict`, `8ball run --seed 7` (no warnings, headline in the stated range), template tests.
