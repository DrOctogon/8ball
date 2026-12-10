#!/usr/bin/env bash
# Scenario grid for the DTC cohort model: COGS x retail floor x non-DTC marketing lump.
# Each variant is dtc-cohort.8ball.yaml with sed edits; optimize (seed 1), apply the best point,
# then re-run it at 5,000 trials to report the numbers. Outputs land in runs/.
set -euo pipefail
cd "$(dirname "$0")"
B=/Users/tylerkrebs/workspace/8ball/target/release/8ball
mkdir -p runs
for cogs in 1.50 1.20; do
  for floor in yes no; do
    for other in 0 100000; do
      id="c${cogs}_floor-${floor}_other${other}"
      f="runs/$id.8ball.yaml"
      sed -e "s/^  cogs: 1.50$/  cogs: $cogs/" \
          -e "s/^  other_marketing_budget: 0$/  other_marketing_budget: $other/" \
          dtc-cohort.8ball.yaml > "$f"
      [ "$floor" = no ] && sed -i '' '/^    - retail_contribution >= 0.25$/d' "$f"
      grep -q "cogs: $cogs" "$f" && grep -q "other_marketing_budget: $other" "$f"
      "$B" validate "$f" > "runs/$id.validate.txt" 2>&1
      rm -f "runs/$id.opt.8ball.yaml"
      "$B" optimize "$f" --seed 1 --max-candidates 600 --json --apply "runs/$id.opt.8ball.yaml" > "runs/$id.opt.json" 2>/dev/null || true  # exits non-zero when infeasible
      if [ -f "runs/$id.opt.8ball.yaml" ]; then
        "$B" run "runs/$id.opt.8ball.yaml" --seed 1 --json > "runs/$id.run.json"
      fi
      echo "done $id"
    done
  done
done
python3 summarize.py

# Carry test: retail as a loss-leader at $3.59 (passes velocity), DTC and Amazon at the $5.00 cap
# (DTC's best LTV/CAC price), sweep DTC acquisition spend x subscription. Also the LTV/CAC price grid.
: > runs/carry.txt
for c in 1.50 1.20; do
  f=runs/carry_c$c.8ball.yaml
  sed -e "s/initial: 3.49 }/initial: 3.59 }/" \
      -e "s/max: 5.00, step: 0.10, initial: 3.00 }/max: 5.00, step: 0.10, initial: 5.00 }/" \
      -e "s/max: 5.00, step: 0.10, initial: 2.50 }/max: 5.00, step: 0.10, initial: 5.00 }/" \
      "runs/c${c}_floor-no_other0.8ball.yaml" > "$f"
  "$B" validate "$f" | tail -1
  for spec in "--output cumulative_profit_m18 --stat prob_above --threshold 0" "--output total_units" \
              "--output dtc_ltv_to_cac" "--output retail_velocity --stat prob_above --threshold 1.5"; do
    # shellcheck disable=SC2086
    "$B" decision-table "$f" --vars dtc_acquisition_per_month,subscription_discount $spec --points 5 --seed 1 >> runs/carry.txt
  done
  for spec in "" "--stat prob_above --threshold 1"; do
    # shellcheck disable=SC2086
    "$B" decision-table "$f" --vars dtc_price_per_can,subscription_discount --output dtc_ltv_to_cac $spec --points 11 --seed 1 >> "runs/ltv_c$c.txt"
  done
done
