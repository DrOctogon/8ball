# ADR-0004: Own Excel-compatible formula engine compiled to columnar IR

- Status: Proposed — confirm after M0 spike
- Context: Simulation needs to evaluate the model 10^4–10^6 times. Per-trial spreadsheet recalc (Crystal Ball's approach) is slow.
- Decision: Parse an Excel-compatible formula subset into a typed IR evaluated over vectors of trials (block of 4,096). Spike IronCalc (Rust spreadsheet engine, MIT/Apache) for parser/function reuse; adopt only if it can feed a vectorized evaluator.
- Consequences: function coverage is curated, not full Excel; linter reports unsupported functions.
