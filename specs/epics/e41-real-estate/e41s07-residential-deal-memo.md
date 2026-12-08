# Story e41s07: residential deal memo example

**type:** docs · **risk:** P3 (1 BCP) · **context:** docs/guide, report

## Requirements
- A worked deal memo for one residential deal: `8ball report templates/re-res-single-family-rental.8ball.yaml --seed 7 --pdf deal-memo.pdf`
  and `8ball scenarios ... --pdf deal-memo-scenarios.pdf`, documented in the residential tutorial
  (desktop: File → Export PDF…, Decisions → Scenarios → Export PDF…).
- The commands run in CI (doc examples); no PDF is committed (the docs ship no example PDFs).

## Verification
- `cargo test -p eightball-cli --test doc_examples`.
