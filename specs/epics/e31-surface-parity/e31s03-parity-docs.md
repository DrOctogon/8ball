# Story e31s03: Generated parity table

**type:** docs · **risk:** P3 (1 BCP) · **context:** docs, cli

**Context:** Users need to see which surface offers what; the registry of e31s01 holds the answer.

## Requirements

#### ADDED: `docs/parity.md`

- Generated from `specs/parity.yaml`: one row per capability, one column per surface (entry points in code
  spans, `n/a` or **gap**), followed by the reasons for every `n/a` and `gap`. Not edited by hand.
- The parity test regenerates it in memory and fails when the committed file differs;
  `EIGHTBALL_WRITE_PARITY=1 cargo test -p eightball-cli --bin 8ball parity` rewrites it (the "script").
- Linked from docs/v2.md and the R README.

## Steps

See `e31s03-tasks.yaml`.

## Acceptance

- CI fails when the registry changes without regenerating docs/parity.md.

## Out of scope

- The user-guide restructuring (e32).
