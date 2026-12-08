# Story e41s12: re-com-deal-portfolio

**type:** template · **risk:** P3 (1 BCP) · **context:** templates/, eightball-templates registry, docs, desktop gallery

## Requirements
- Choose among six commercial deals under an equity budget and a risk limit: each deal's equity, uncertain value created, correlated market factor; `8ball optimize` (grid over the 64 take-or-skip combinations) maximizes expected value created subject to the budget and a CVaR floor.
- Header: business question, mechanics, units and conventions, seed-7 results, and where each
  number comes from (a primary public source the author opened, with series ID, URL and access
  date, or "illustrative assumption"); cap rates, market rents and construction costs are
  illustrative unless taken from a verified primary source.
- The header carries the note: "This model supports one decision under the stated assumptions. It
  is not investment advice; guidance will be added in a future version of 8ball."
- US market. Registered (registry, gallery under Real estate, Python test) via
  specs/epics/e41-real-estate/COMMERCIAL-REGISTRATION.md, covered by
  crates/eightball-cli/tests/real_estate_commercial_templates.rs, listed in docs/guide/build-a-model.md.

## Verification
- `8ball validate --strict`
- `8ball optimize --seed 7`
