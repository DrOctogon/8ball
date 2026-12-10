#!/bin/sh
# Direct-to-store grid: sed COGS, launch budget and (optionally) drop the retail floor in copies of
# dsd.8ball.yaml, then optimize each (seed 1). floor=no shows whether retail as a loss-leader works.
# The same grid on base.8ball.yaml (distributor route) gives the comparison, file prefix "dist_".
set -e
B=/Users/tylerkrebs/workspace/8ball/target/release/8ball
cd "$(dirname "$0")"; mkdir -p grid
for m in dsd dist; do src=$m.8ball.yaml; p=; [ $m = dist ] && { src=base.8ball.yaml; p=dist_; }
for c in 1.50 1.20; do for b in 250000 100000 50000; do for fl in yes no; do
  f=grid/${p}c${c}_b${b}_floor${fl}.8ball.yaml
  sed -e "s/^  cogs: 1.50\$/  cogs: $c/" -e "s/^  launch_marketing_budget: 250000\$/  launch_marketing_budget: $b/" $src > $f
  [ $fl = no ] && sed -i '' '/^    - retail_contribution >= 0.25$/d' $f
  grep -q "^  cogs: $c\$" $f && grep -q "^  launch_marketing_budget: $b\$" $f || { echo "sed failed $f"; exit 1; }
  [ $fl = yes ] && { grep -q "retail_contribution >= 0.25" $f || { echo "floor missing $f"; exit 1; }; }
  [ $fl = no ] && { ! grep -q "retail_contribution >= 0.25" $f || { echo "floor not removed $f"; exit 1; }; }
  $B validate $f > ${f%.8ball.yaml}.validate.txt 2>&1
  $B optimize $f --seed 1 --json > ${f%.8ball.yaml}.opt.json || true
done; done; done; done
