# Story e40s05: winery-packaging-cost-lock

**type:** template · **risk:** P3 (1 BCP) · **context:** templates/, eightball-templates registry, docs, desktop gallery

## Requirements
- Glass and packaging cost per case forecast from the BLS PPI for glass container manufacturing (fetched snapshot with .meta.json); lock a 12-month fixed-price supply contract or buy at market; VaR/CVaR.
- Header: business question, mechanics, seed-7 results, and where each number comes from (a primary
  source the author opened, with URL and access date, or "illustrative assumption").
- US market: TTB federal excise and three-tier distribution where relevant; currency and tax rates
  are inputs. No health claims.
- Registered (registry, gallery under Wine, Python test), covered by
  crates/eightball-cli/tests/winery_templates.rs, listed in docs/guide/build-a-model.md.

## Verification
- `8ball validate --strict`, `8ball run --seed 7` (no warnings, headline in the stated range), template tests.
