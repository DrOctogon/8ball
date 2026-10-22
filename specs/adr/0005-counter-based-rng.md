# ADR-0005: Counter-based RNG for reproducibility

- Status: Accepted (2026-10-22)
- Decision: Philox4x32-10 keyed by (seed, assumption id hash, trial index). LHS strata permutations derived from the same key space. Sobol via direction numbers (Joe-Kuo) with Owen scrambling seeded identically.
- Rationale: sample values independent of thread count and block scheduling → bit-identical replay; enables common random numbers across optimization candidates.
- Note: cross-platform bit-identity of transcendental functions is not guaranteed; receipts record platform; cross-platform results are statistically identical.
