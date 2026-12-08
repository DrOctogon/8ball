# Story e41s09: re-com-multi-tenant-acquisition

**type:** template · **risk:** P3 (1 BCP) · **context:** templates/, eightball-templates registry, docs, desktop gallery

## Requirements
- Buy a multi-tenant retail or light-industrial property with a rent roll: lease rollover by tenant, renewal probability, downtime and re-leasing cost, credit loss, exit cap rate; levered IRR and minimum DSCR with percentiles and chance of loss; named scenarios base, recession and rate shock run with common random numbers; 39-year nonresidential straight-line depreciation and lending terms (LTV, DSCR, debt yield) as editable inputs.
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
- `8ball scenarios --seed 7 (order base, recession, rate_shock)`
- `8ball tornado`
