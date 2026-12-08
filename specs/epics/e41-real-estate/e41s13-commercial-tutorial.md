# Story e41s13: commercial-tutorial

**type:** docs and tests · **risk:** P3 (1 BCP) · **context:** templates/, eightball-templates registry, docs, desktop gallery

## Requirements
- docs/guide/tutorial-real-estate-commercial.md: build a small multi-tenant acquisition model from scratch, run it, read levered IRR and DSCR percentiles and the chance of loss, tornado, scenarios (base, recession, rate shock), the decision; desktop first with real UI labels and CLI equivalents in ```sh run blocks checked by crates/eightball-cli/tests/doc_examples.rs; then open the full template.
- Carries the note: "This model supports one decision under the stated assumptions. It is not
  investment advice; guidance will be added in a future version of 8ball."

## Verification
- `8ball validate --strict`
- `cargo test -p eightball-cli --test doc_examples`
