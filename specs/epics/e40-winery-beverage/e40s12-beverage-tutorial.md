# Story e40s12: functional beverage tutorial

**type:** docs · **risk:** P3 (1 BCP) · **context:** docs/guide, doc-example checker

## Requirements
- docs/guide/tutorial-beverage.md: build a small retail-launch model from scratch (inputs, an
  assumption, a formula, an output), run it, read certainty and percentiles, run a tornado, make
  the go/no-go call, open `beverage-retail-launch` and compare.
- Desktop first (real UI labels from apps/desktop/src), CLI equivalents as ```sh run blocks with
  `# =>` expectations; the model file as a ```yaml file= block (checker extension).
- Linked from docs/guide/README.md and getting-started.md; CHANGELOG and what's new entries.

## Verification
- `cargo test -p eightball-cli --test doc_examples`.
