# Story e41s14: commercial-deal-memo

**type:** docs and tests · **risk:** P3 (1 BCP) · **context:** templates/, eightball-templates registry, docs, desktop gallery

## Requirements
- Worked deal memo: `8ball report templates/re-com-multi-tenant-acquisition.8ball.yaml --pdf ...` documented in the commercial tutorial and run in CI (the PDF is not committed); template tests in crates/eightball-cli/tests/real_estate_commercial_templates.rs (strict validation, seed-7 stability, headline ranges, scenario order, optimizer pick).
- Carries the note: "This model supports one decision under the stated assumptions. It is not
  investment advice; guidance will be added in a future version of 8ball."

## Verification
- `8ball validate --strict`
- `cargo test -p eightball-cli --test real_estate_commercial_templates`
