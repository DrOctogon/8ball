# ADR-0004: IronCalc parser front end + own columnar evaluator

- Status: Accepted (2026-10-22) after spike `specs/archive/spikes/SPIKE-ironcalc.md`
- Context: Simulation evaluates the model 10^4–10^6 times. Per-trial spreadsheet recalc (Crystal Ball's approach) is slow.
- Decision: Parse formulas with `ironcalc_base` (pinned `=0.9.1`) to get Excel-compatible syntax and function names. Lower the AST into 8ball's own typed IR, evaluated over vectors of trials (blocks of 4,096). All of this sits behind the `eightball-formula` crate boundary.
- Consequences: function coverage is curated (start with roughly 60 finance and math functions); the linter reports unsupported functions; we produce our own error spans because IronCalc's positions are unreliable.
