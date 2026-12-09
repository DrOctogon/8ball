# Story e42s02: da-grape-contract-risk-attitude and the risk-attitude tutorial

**type:** template + docs · **risk:** P3 (1 BCP) · **context:** templates/, docs/guide, doc-example checker

## Requirements
- Winery fixed grape contract vs spot market (and half of each): expected value vs certainty equivalent under exponential utility; the choice flips with risk tolerance (tree rolled back at several R; break-evens pinned in tests).
- Header: the question, the mechanics, a hand check of the headline numbers, and "every number is
  an illustrative assumption". Plain language; formulas only in side notes.
- Tutorial (15-20 minutes): builds the idea step by step in ```yaml file= blocks, every command a
  ```sh run block with `# =>` checks, then opens the template.

## Verification
- `8ball validate --strict`; `cargo test -p eightball-cli --test decision_analysis_templates --test doc_examples`.
