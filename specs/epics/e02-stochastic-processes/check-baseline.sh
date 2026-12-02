#!/usr/bin/env bash
# Existing per-period templates must keep bit-identical outputs (seed 9, 3,000 trials).
set -euo pipefail
cd "$(dirname "$0")/../../.."
for t in templates/saas-dcf.8ball.yaml templates/competitive-pricing.8ball.yaml templates/sq-policy.8ball.yaml; do
  cargo run -q -p eightball-cli -- --json run --trials 3000 --seed 9 "$t" |
    python3 -c "import json,sys; d=json.load(sys.stdin); print('$t', json.dumps(d['receipt']['outputs_sha256'], sort_keys=True))"
done | diff - specs/epics/e02-stochastic-processes/per-period-baseline.txt
echo "per-period templates bit-identical"
