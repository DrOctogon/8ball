# Story e41s08: re-com-office-lease-renew-vs-relocate

**type:** template · **risk:** P3 (1 BCP) · **context:** templates/, eightball-templates registry, docs, desktop gallery

## Requirements
- Tenant view of an expiring office lease: renew at the landlord's renewal rent, or relocate to new space with a tenant improvement (TI) allowance and free rent, paying moving costs and losing productive days to downtime; NPV of occupancy cost over the new lease term; the decision (renew or relocate) and its certainty.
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
- `8ball decision-table on the choice`
- `8ball run --seed 7`
