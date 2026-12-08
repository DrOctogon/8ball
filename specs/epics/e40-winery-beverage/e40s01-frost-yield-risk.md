# Story e40s01: winery-frost-yield-risk

**type:** template · **risk:** P3 (1 BCP) · **context:** templates/, eightball-templates registry, docs, desktop gallery

## Requirements
- Spring frost nights in the bud-break window counted from a NASA POWER daily minimum temperature snapshot for a Napa Valley point (data/ with .meta.json); yield loss per frost night and the cost of wind machines as illustrative assumptions; NPV of protection over its life with certainty.
- Header: business question, mechanics, seed-7 results, and where each number comes from (a primary
  source the author opened, with URL and access date, or "illustrative assumption").
- US market: TTB federal excise and three-tier distribution where relevant; currency and tax rates
  are inputs. No health claims.
- Registered (registry, gallery under Wine, Python test), covered by
  crates/eightball-cli/tests/winery_templates.rs, listed in docs/guide/build-a-model.md.

## Verification
- `8ball validate --strict`, `8ball run --seed 7` (no warnings, headline in the stated range), template tests.
