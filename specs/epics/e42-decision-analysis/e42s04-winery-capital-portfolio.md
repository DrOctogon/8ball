# Story e42s04: da-winery-capital-portfolio and the portfolio tutorial

**type:** template + docs · **risk:** P3 (1 BCP) · **context:** templates/, docs/guide, doc-example checker

## Requirements
- Tasting room, bottling line, frost fans, club app: costs, correlated NPV distributions; optimize under a capital budget and a CVaR floor; compare with ranking by mean NPV.
- Header: the question, the mechanics, a hand check of the headline numbers, and "every number is
  an illustrative assumption". Plain language; formulas only in side notes.
- Tutorial (15-20 minutes): builds the idea step by step in ```yaml file= blocks, every command a
  ```sh run block with `# =>` checks, then opens the template.

## Verification
- `8ball validate --strict`; `cargo test -p eightball-cli --test decision_analysis_templates --test doc_examples`.
