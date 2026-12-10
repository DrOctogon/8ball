# e43 handoff: winery-club-loyalty-points (e43s07)

Branch `feat/e43-wine-club` (local, not pushed).

## Done
- `templates/winery-club-loyalty-points.8ball.yaml`: base run = no programme; scenarios
  `flat_points`, `anniversary_bonus`, `status_tiers`, `expiring_points` (input `programme` 1-4);
  decision `choose_programme` repeats the choice for `voi` / `decision-table`
  (`IF(choose_programme > 0, choose_programme, programme)`, supervisor decision). Programme fixed
  cost carried after year 5 as a perpetuity (supervisor decision; $77,867 today).
- Registry, Python list, gallery count 10 → 11, build-a-model table, CHANGELOG, what's new,
  SCOPE_LATEST, epic story e43s07 with spec and tasks, tutorial step 10 and "What to do" item 7.
- Tests in `crates/eightball-cli/tests/wine_club_templates.rs`: scenario headline ranges,
  decision table = scenarios (mean and P5), VOI ranks `gold_cut` first, closed-form terminal
  value = run-off to month 3,000 (anniversary and flat designs).

## Checks
- Independent Python (`/tmp/e43-loyalty/check.py`: explicit cohorts, run-off months 61-3000):
  all five designs at the modes match a fixed-assumption copy to 1e-11 relative; two seed-7
  trials per scenario from trials.csv match to $0.00001 (run-off truncation of the fixed-cost
  perpetuity).
- The other 70 templates: `run --seed 7 --json` minus run id and timing identical to the engine
  before the change.

## Open
- Results depend on illustrative effect sizes; anniversary bonus later anniversaries use an
  even-spread shortcut ($5,781 less club value at the modes than exact cohort anniversaries).
