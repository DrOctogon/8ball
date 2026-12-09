# Tutorial: which capital projects should the winery fund?

A winery has $1.75 million of capital this year and four projects: a tasting room, a bottling
line, frost fans and a wine club app. Each has a cost and an uncertain net present value (NPV:
the present value of its future cash flows less its cost). The usual way to choose is to rank
the projects by mean NPV and fund down the list until the money runs out. In this tutorial you
let `8ball optimize` choose instead, under the budget and a floor on the bad outcomes, and see
why the correlations between projects change the answer's risk. Then you open the
`da-winery-capital-portfolio` template. Plan for 15 to 20 minutes. Part of
[Decision analysis](decision-analysis.md).

**What you need:** the `8ball` command (see [Getting started](getting-started.md)), run in a
folder that contains the 8ball `templates/` folder; or the desktop app (**Decisions →
Optimize**).

All numbers are illustrative assumptions in $ thousands:

| Project | Cost | Mean NPV | Spread (sd) |
|---|---|---|---|
| Tasting room | 1,000 | 560 | 450 |
| Bottling line | 700 | 360 | 90 |
| Frost fans | 450 | 250 | 160 |
| Club app | 300 | 150 | 130 |

The tasting room has the best mean but by far the widest spread: it depends on visitor traffic.
The bottling line is a near-sure saving.

## 1. Rank by mean NPV

Ranked by mean NPV, the winery funds the tasting room (1,000), then the bottling line (700). The
frost fans (450) and the app (300) no longer fit in the 50 left. Save the projects as a model in
`portfolio.8ball.yaml`: one assumption per project's present value, one 0-or-1 decision per
project (1 = fund it; the initial values are the ranking's pick) and the portfolio's NPV as the
output, with its downside risk.

```yaml file=portfolio.8ball.yaml
schema: 8ball/v0
name: Winery capital projects
settings:
  trials: 5000
  seed: 42
inputs:
  cost_tasting_room: 1000
  cost_bottling_line: 700
  cost_frost_fans: 450
  cost_club_app: 300
assumptions:
  pv_tasting_room: { dist: { type: normal, mean: 1560, sd: 450 } }
  pv_bottling_line: { dist: { type: normal, mean: 1060, sd: 90 } }
  pv_frost_fans: { dist: { type: normal, mean: 700, sd: 160 } }
  pv_club_app: { dist: { type: normal, mean: 450, sd: 130 } }
decisions:
  fund_tasting_room: { type: integer, min: 0, max: 1, initial: 1 }
  fund_bottling_line: { type: integer, min: 0, max: 1, initial: 1 }
  fund_frost_fans: { type: integer, min: 0, max: 1, initial: 0 }
  fund_club_app: { type: integer, min: 0, max: 1, initial: 0 }
formulas:
  portfolio_npv: fund_tasting_room * (pv_tasting_room - cost_tasting_room) + fund_bottling_line * (pv_bottling_line - cost_bottling_line) + fund_frost_fans * (pv_frost_fans - cost_frost_fans) + fund_club_app * (pv_club_app - cost_club_app)
outputs:
  portfolio_npv:
    certainty: { min: 0 }
    risk: { confidence: 0.95 }
optimize:
  objectives:
    - { maximize: { output: portfolio_npv, stat: mean } }
  constraints:
    - "1000 * fund_tasting_room + 700 * fund_bottling_line + 450 * fund_frost_fans + 300 * fund_club_app <= 1750"
  trials_per_candidate: 5000
```

Run the ranking's pick:

```sh run
8ball run --seed 7 portfolio.8ball.yaml
# => mean                916.40
# => CVaR = -37.8982
```

A mean of about 916, but look at the last risk line. **CVaR** (conditional value at risk) is the
average of the worst 5% of outcomes: about −38. In a bad year for visitors the pair loses money,
because nearly all of its spread comes from the tasting room.

## 2. Let the optimizer choose within the budget

The `optimize` section asks for the highest mean NPV, with the projects' total cost at most
1,750. Four yes-or-no decisions make 16 possible sets, so 8ball simply tries them all (a grid)
and simulates every set with the same random draws, so the sets compare fairly.

```sh run
8ball optimize --seed 7 portfolio.8ball.yaml
# => fund_bottling_line=0, fund_club_app=1, fund_frost_fans=1, fund_tasting_room=1
```

The best mean within the budget is the tasting room, the frost fans and the app (cost 1,750), at
about 956: more than the ranking's 916, because ranking stops at the first project that does not
fit, while the optimizer finds the combination that uses the budget best.

## 3. Add a floor on the bad outcomes

The owner can live with a lower average but not with losing money in a bad year. Require the
worst-5% average to be at least 100: add a `requirements` line to the `optimize` section.

```yaml file=portfolio.8ball.yaml
schema: 8ball/v0
name: Winery capital projects
settings:
  trials: 5000
  seed: 42
inputs:
  cost_tasting_room: 1000
  cost_bottling_line: 700
  cost_frost_fans: 450
  cost_club_app: 300
assumptions:
  pv_tasting_room: { dist: { type: normal, mean: 1560, sd: 450 } }
  pv_bottling_line: { dist: { type: normal, mean: 1060, sd: 90 } }
  pv_frost_fans: { dist: { type: normal, mean: 700, sd: 160 } }
  pv_club_app: { dist: { type: normal, mean: 450, sd: 130 } }
decisions:
  fund_tasting_room: { type: integer, min: 0, max: 1, initial: 1 }
  fund_bottling_line: { type: integer, min: 0, max: 1, initial: 1 }
  fund_frost_fans: { type: integer, min: 0, max: 1, initial: 0 }
  fund_club_app: { type: integer, min: 0, max: 1, initial: 0 }
formulas:
  portfolio_npv: fund_tasting_room * (pv_tasting_room - cost_tasting_room) + fund_bottling_line * (pv_bottling_line - cost_bottling_line) + fund_frost_fans * (pv_frost_fans - cost_frost_fans) + fund_club_app * (pv_club_app - cost_club_app)
outputs:
  portfolio_npv:
    certainty: { min: 0 }
    risk: { confidence: 0.95 }
optimize:
  objectives:
    - { maximize: { output: portfolio_npv, stat: mean } }
  constraints:
    - "1000 * fund_tasting_room + 700 * fund_bottling_line + 450 * fund_frost_fans + 300 * fund_club_app <= 1750"
  requirements:
    - { output: portfolio_npv, stat: cvar, op: ge, value: 100 }
  trials_per_candidate: 5000
```

`--log` prints every set the optimizer tried:

```sh run
8ball optimize --seed 7 --log portfolio.8ball.yaml
# => #15   fund_bottling_line=1, fund_club_app=1, fund_frost_fans=1, fund_tasting_room=0  |  max mean(portfolio_npv) 759.406124  |  cvar(portfolio_npv) 305.220062 >= 100
```

The answer is now the bottling line, the frost fans and the app (cost 1,450): mean about 759,
worst-5% average about 305. It gives up about 197 of mean NPV against the best-mean set, and
leaves 300 of the budget unspent, for a result that stays well above zero even in a bad year.
Every set within the budget that includes the tasting room fails the floor: its spread alone
pulls the worst 5% below zero.
Sets marked `[infeasible]` with `NaN` are over budget and are not simulated.

## 4. Why correlation matters

The projects do not move independently. The tasting room and the app both live on visitor
traffic, so a bad year for one is a bad year for the other. The frost fans pay off in frost
years, when the bottling line has less wine to bottle, so those two move in opposite directions.
The template adds these as rank correlations (0.6 and −0.5):

```yaml snippet
correlations:
  method: gaussian_copula
  pairs:
    - [pv_tasting_room, pv_club_app, 0.6]      # both live on visitor traffic
    - [pv_bottling_line, pv_frost_fans, -0.5]  # frost years: fans pay, less wine to bottle
```

**Desktop.** Press **Templates**, choose **Decision analysis** and open **Decision analysis:
winery capital projects under a budget (portfolio)**; then **Decisions → Optimize** and press
**▶ Optimize**. The chart shows every candidate (grey = infeasible) and the **Best solution**;
**Apply to model** sets the decisions to it.

**Command line.**

```sh run
8ball optimize --seed 7 --log templates/da-winery-capital-portfolio.8ball.yaml
# => #14   fund_bottling_line=0, fund_club_app=1, fund_frost_fans=1, fund_tasting_room=1  |  max mean(portfolio_npv) 955.653629  |  cvar(portfolio_npv) -206.039776 >= 100  [infeasible]
# => #15   fund_bottling_line=1, fund_club_app=1, fund_frost_fans=1, fund_tasting_room=0  |  max mean(portfolio_npv) 758.947595  |  cvar(portfolio_npv) 366.996237 >= 100
```

Compare the worst-5% averages with and without the correlations (the means barely change, since
correlation does not move an average):

| Set | Cost | Mean NPV | Worst 5%, independent | Worst 5%, correlated |
|---|---|---|---|---|
| Tasting room + bottling line (ranking) | 1,700 | 916 | −38 | −38 |
| Tasting room + frost fans + app (best mean) | 1,750 | 956 | −72 | −206 |
| Bottling line + frost fans + app (chosen) | 1,450 | 759 | 305 | 367 |
| Bottling line + frost fans | 1,150 | 609 | 225 | 323 |
| Tasting room + app | 1,300 | 707 | −249 | −399 |

Projects that move together add their bad years: the tasting room with the app is much riskier
than the two spreads suggest on their own. Projects that move in opposite directions hedge each
other: the bottling line with the frost fans is safer than their spreads suggest. Ignoring the
correlations would put the best-mean set's worst-5% average at −72 instead of −206. With a
tighter floor of 320, no set would pass if you ignored them; with them, the chosen set passes.
The ranking's pair is unchanged because those two projects are not correlated.

> Side note: for normal NPVs, sd(A + B) = √(sd_A² + sd_B² + 2 ρ sd_A sd_B), and the worst-5%
> average is mean − 2.063 × sd; a rank correlation r is an ordinary correlation of
> 2 sin(π r / 6) (0.6 → 0.618, −0.5 → −0.518). The template header works through the three
> main sets.

## 5. Use it for your own projects

Replace the costs, the present values' means and spreads, the correlations, the budget and the
floor with your own. With more than a handful of projects the optimizer searches instead of
trying every set; keep the `requirements` floor, and read the `--log` to see how much mean NPV
the floor costs you. The header of the template has the whole hand check.
