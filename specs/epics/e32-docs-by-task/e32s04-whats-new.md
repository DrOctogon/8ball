# Story e32s04: What's new per release

**type:** docs · **risk:** P3 (1 BCP) · **context:** docs

**Context:** CHANGELOG.md is complete but written for developers. Users want to know what each release
changed for them.

## Requirements

#### ADDED: `docs/whats-new.md`

- One section per release, v1.0.0-rc.1 through v4.0.0-rc.2, plus "Unreleased" for v5: user-visible changes
  from CHANGELOG.md in plain language, with links to guide pages.

## Steps

See `e32s04-tasks.yaml`.

## Acceptance

- Every release in CHANGELOG.md has a section; links resolve.

## Out of scope

- Changing CHANGELOG.md beyond its [Unreleased] entry.
