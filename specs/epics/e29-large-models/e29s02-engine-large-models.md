# Story e29s02: Engine evaluation of a 100k-formula model over 10k trials

**type:** perf · **risk:** P1 (3 BCP, engine) · **context:** eightball-formula program, eightball-sim runner

## Requirements

#### MODIFIED: Engine performance
- A generator (committed) writes a 100k-formula model (chains and fan-ins over a few uncertain
  assumptions); its 10k-trial run time and peak memory are measured and documented.
- The real hotspot found by profiling is optimised; results stay bit-identical.

## Verification
- Every template `8ball run --seed 7 --json` identical before/after (excluding run id and
  timing); `cargo test --workspace`; benchmark numbers in docs.
