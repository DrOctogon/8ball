# Story e41s06: residential tutorial and Real estate gallery category

**type:** docs · **risk:** P3 (1 BCP) · **context:** docs/guide, desktop gallery, doc-example checker

## Requirements
- docs/guide/tutorial-real-estate-residential.md, desktop first with CLI equivalents: build a small
  single-family rental model from scratch (`yaml file=` blocks), run it, read IRR/NPV percentiles
  and the chance of loss, a tornado, scenarios (base, recession, rate shock), make the decision,
  then open re-res-single-family-rental. Includes the not-investment-advice note.
- Every CLI step is a `sh run` block with `# =>` expectations (crates/eightball-cli/tests/doc_examples.rs);
  desktop steps use the app's real labels.
- Desktop gallery: a Real estate category for `re-*` ids and futura-apartments; one Tutorial link
  per category, so it opens docs/guide/tutorial-real-estate.md, which links the residential and
  (from the commercial half) commercial tutorials.
- Linked from docs/guide/README.md and docs/guide/getting-started.md.

## Verification
- `cargo test -p eightball-cli --test doc_examples`; `npm run build`; the gallery Playwright test
  (Real estate chip, cards, Tutorial link, axe).
