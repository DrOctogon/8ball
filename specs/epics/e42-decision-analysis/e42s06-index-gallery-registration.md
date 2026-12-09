# Story e42s06: index page, gallery category and registration

**type:** docs + desktop · **risk:** P3 (1 BCP) · **context:** templates registry, TemplateGallery, docs

## Requirements
- docs/guide/decision-analysis.md: who each tutorial is for, its question, time needed; links.
- Register the five templates (crates/eightball-templates), gallery category 'Decision analysis'
  for ids starting `da-` with a Tutorial link to decision-analysis.md.
- Tests: crates/eightball-cli/tests/decision_analysis_templates.rs (strict validation, seed-7
  stability, headline numbers), Python test; build-a-model table, guide README and getting-started
  links, CHANGELOG, what's new, README.
- Playwright gallery check with axe.

## Verification
- `cargo test -p eightball-templates -p eightball-cli`; `npm run build`; Playwright gallery test.
