# Spike: YAML crate

Date: 2026-10-22. **Chosen: `serde-saphyr` 2.x** (MIT/Apache, `unsafe` forbidden, fuzzed, panic-free).

- `serde_yaml` is deprecated and `serde_yml` is unmaintained; both were rejected.
- serde-saphyr reports errors with a line, a column and a rendered snippet (`unknown field 'sdev', expected one of mean, sd`). That's what agents and the linter need.
- Limitation: comments are lost on round-trip, so `8ball fmt` drops them. The desktop app edits the text through CodeMirror/Yjs, not via re-serialization, so user comments survive in the app.
