# Story e41s10: re-com-industrial-development

**type:** template · **risk:** P3 (1 BCP) · **context:** templates/, eightball-templates registry, docs, desktop gallery

## Requirements
- Ground-up industrial (warehouse) development: land, hard and soft costs with overrun risk, hard-cost escalation forecast from the fetched PPI for new warehouse building construction (FRED PCU236221236221), construction loan interest, construction and lease-up time; sale at stabilisation vs hold; profit on cost and the development yield spread over the exit cap rate.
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
- `8ball run --seed 7`
- `8ball decision-table on sell vs hold`
