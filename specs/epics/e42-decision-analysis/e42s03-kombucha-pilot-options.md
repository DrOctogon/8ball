# Story e42s03: da-kombucha-pilot-options and the staged-decisions tutorial

**type:** template + docs · **risk:** P3 (1 BCP) · **context:** templates/, docs/guide, doc-example checker

## Requirements
- Kombucha pilot in one region with go-national / extend / stop decisions at months 6 and 12: staged decision tree with Bayesian learning; value of the option against committing now.
- Header: the question, the mechanics, a hand check of the headline numbers, and "every number is
  an illustrative assumption". Plain language; formulas only in side notes.
- Tutorial (15-20 minutes): builds the idea step by step in ```yaml file= blocks, every command a
  ```sh run block with `# =>` checks, then opens the template.

## Verification
- `8ball validate --strict`; `cargo test -p eightball-cli --test decision_analysis_templates --test doc_examples`.
