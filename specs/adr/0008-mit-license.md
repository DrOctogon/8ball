# ADR-0008: MIT license and dependency policy

- Status: Accepted (2026-10-22)
- Decision: Project licensed MIT. Dependencies must be MIT, Apache-2.0, BSD, ISC, Zlib, or similarly permissive. GPL/AGPL and non-commercial model weights are not bundled. Enforced with `cargo-deny` and a JS license checker in CI.
