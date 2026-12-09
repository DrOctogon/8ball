# Story e42s01: da-market-test-value and the decision-tree tutorial

**type:** template + docs · **risk:** P3 (1 BCP) · **context:** templates/, docs/guide, doc-example checker

## Requirements
- Should a beverage brand pay for a market test before a national launch? Decision tree, EVPI, value of the test's imperfect information from its accuracy (Bayes), break-even test cost.
- Header: the question, the mechanics, a hand check of the headline numbers, and "every number is
  an illustrative assumption". Plain language; formulas only in side notes.
- Tutorial (15-20 minutes): builds the idea step by step in ```yaml file= blocks, every command a
  ```sh run block with `# =>` checks, then opens the template.

## Verification
- `8ball validate --strict`; `cargo test -p eightball-cli --test decision_analysis_templates --test doc_examples`.
