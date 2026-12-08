# Story e41s11: re-com-refinance-rate-risk

**type:** template · **risk:** P3 (1 BCP) · **context:** templates/, eightball-templates registry, docs, desktop gallery

## Requirements
- A maturing commercial mortgage: NOI path and the 10-year Treasury at maturity (forecast from the fetched FRED GS10 snapshot) plus a lender spread; new loan sized by the lowest of LTV, DSCR and debt-yield constraints; the chance the refinance proceeds fall short of the balance and the equity needed (mean, P95, CVaR).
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
