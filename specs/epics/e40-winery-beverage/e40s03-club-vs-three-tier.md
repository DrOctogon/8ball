# Story e40s03: winery-club-vs-three-tier

**type:** template · **risk:** P3 (1 BCP) · **context:** templates/, eightball-templates registry, docs, desktop gallery

## Requirements
- Wine club (sign-ups, churn, shipments) vs three-tier distribution (distributor and retailer margins); federal excise per wine gallon with CBMA small-producer credits cited from TTB; optimize the share of cases sold direct.
- Header: business question, mechanics, seed-7 results, and where each number comes from (a primary
  source the author opened, with URL and access date, or "illustrative assumption").
- US market: TTB federal excise and three-tier distribution where relevant; currency and tax rates
  are inputs. No health claims.
- Registered (registry, gallery under Wine, Python test), covered by
  crates/eightball-cli/tests/winery_templates.rs, listed in docs/guide/build-a-model.md.

## Verification
- `8ball validate --strict`, `8ball run --seed 7` (no warnings, headline in the stated range), template tests.
