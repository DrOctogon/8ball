# Story e42s05: da-sensitivity-and-scenarios and the scenarios tutorial

**type:** template + docs · **risk:** P3 (1 BCP) · **context:** templates/, docs/guide, doc-example checker

## Requirements
- Compact winery model: tornado, two-way decision table, scenario discovery, named scenarios with common random numbers, and a report for a decision-maker (8ball report).
- Header: the question, the mechanics, a hand check of the headline numbers, and "every number is
  an illustrative assumption". Plain language; formulas only in side notes.
- Tutorial (15-20 minutes): builds the idea step by step in ```yaml file= blocks, every command a
  ```sh run block with `# =>` checks, then opens the template.

## Verification
- `8ball validate --strict`; `cargo test -p eightball-cli --test decision_analysis_templates --test doc_examples`.
