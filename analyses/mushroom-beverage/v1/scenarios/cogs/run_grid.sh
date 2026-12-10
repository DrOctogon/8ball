#!/bin/sh
# Feasibility frontier: sed-edit COGS and launch budget into copies of base.8ball.yaml, optimize each (seed 1).
B=/Users/tylerkrebs/workspace/8ball/target/release/8ball
mkdir -p grid
# Grid COGS plus 0.94/0.95 boundary probes (frontier lies between 0.90 and 1.00).
for c in 0.80 0.90 0.94 0.95 1.00 1.10 1.20 1.30 1.50; do for b in 0 50000 100000 250000; do
  f=grid/c${c}_b${b}.8ball.yaml
  sed -e "s/^  cogs: 1.50\$/  cogs: $c/" -e "s/^  launch_marketing_budget: 250000\$/  launch_marketing_budget: $b/" base.8ball.yaml > $f
  grep -q "^  cogs: $c\$" $f && grep -q "^  launch_marketing_budget: $b\$" $f || { echo "sed failed $f"; exit 1; }
  $B validate $f > grid/c${c}_b${b}.validate.txt 2>&1 || { echo "validate failed $f"; exit 1; }
  $B optimize $f --seed 1 --json > grid/c${c}_b${b}.opt.json
done; done
