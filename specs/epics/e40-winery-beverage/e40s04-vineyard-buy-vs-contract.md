# Story e40s04: winery-vineyard-buy-vs-contract

**type:** template · **risk:** P3 (1 BCP) · **context:** templates/, eightball-templates registry, docs, desktop gallery

## Requirements
- Buy and farm a vineyard vs contract the same tonnage over 10 years: land, development, farming cost, yield and grape-price uncertainty, residual land value; NPV with named scenarios run with common random numbers.
- Header: business question, mechanics, seed-7 results, and where each number comes from (a primary
  source the author opened, with URL and access date, or "illustrative assumption").
- US market: TTB federal excise and three-tier distribution where relevant; currency and tax rates
  are inputs. No health claims.
- Registered (registry, gallery under Wine, Python test), covered by
  crates/eightball-cli/tests/winery_templates.rs, listed in docs/guide/build-a-model.md.

## Verification
- `8ball validate --strict`, `8ball run --seed 7` (no warnings, headline in the stated range), template tests.
