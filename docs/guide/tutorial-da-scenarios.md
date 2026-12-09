# Tutorial: which unknowns matter, and how to report it

A winery plans a new rosé for grocery and restaurant accounts through a distributor. It sets the
shelf price and how many cases to make before it knows demand, how demand responds to price, or
its cost per case. In this tutorial you build the model, find which unknown matters most (a
tornado), choose the price and volume (a two-way decision table), find when the launch loses
money (scenario discovery), test a cool summer and a glass shortage (named scenarios), and write
a short report for the decision-maker. Then you open the `da-sensitivity-and-scenarios`
template. Plan for 15 to 20 minutes. Part of [Decision analysis](decision-analysis.md).

**What you need:** the `8ball` command (see [Getting started](getting-started.md)), run in a
folder that contains the 8ball `templates/` folder; or the desktop app.

All numbers are illustrative assumptions in dollars.

## 1. The model

At the $24 reference shelf price the market would buy between 800 and 3,000 cases, most likely
1,800. At another price demand scales with the **price elasticity**: about −2.5 means a 1% higher
price sells about 2.5% fewer cases; it is somewhere between −3.5 and −2. The winery receives half
the shelf price (the distributor and the retailer keep the rest), a case costs $70 to $110 to
make (most likely $85), unsold cases go to a closeout buyer at $60 a case, and the launch's
marketing costs $60,000. The decisions are the shelf price ($18 to $30 in $3 steps; $24 to start)
and the cases made (1,000 to 3,000 in steps of 500; 2,000 to start). Save this as
`rose.8ball.yaml`:

```yaml file=rose.8ball.yaml
schema: 8ball/v0
name: Rosé launch
description: Shelf price and cases for a new rosé through a distributor.
units:
  currency: USD
settings:
  trials: 5000
  seed: 11
inputs:
  reference_price: 24
  winery_share_of_shelf_price: 0.5
  closeout_price_per_case: 60
  launch_marketing: 60000
assumptions:
  demand_cases:
    label: Cases the market would buy at the $24 reference shelf price
    dist: { type: triangular, min: 800, mode: 1800, max: 3000 }
  price_elasticity:
    label: Price elasticity of demand
    dist: { type: uniform, min: -3.5, max: -2.0 }
  cost_per_case:
    label: Cost per case of 12 bottles ($)
    dist: { type: triangular, min: 70, mode: 85, max: 110 }
decisions:
  shelf_price: { type: continuous, min: 18, max: 30, step: 3, initial: 24 }
  cases_made: { type: integer, min: 1000, max: 3000, step: 500, initial: 2000 }
formulas:
  demand_at_price: demand_cases * (shelf_price / reference_price) ^ price_elasticity
  cases_sold: MIN(demand_at_price, cases_made)
  profit: cases_sold * shelf_price * 12 * winery_share_of_shelf_price + (cases_made - cases_sold) * closeout_price_per_case - cases_made * cost_per_case - launch_marketing
outputs:
  profit:
    label: Profit of the rosé launch ($)
    format: currency
    certainty: { min: 0 }
```

```sh run
8ball run rose.8ball.yaml
# => mean             29,940.57
# => certainty P(0 ≤ x ≤ +inf) = 82.22%
```

At $24 and 2,000 cases the launch makes about $29,941 on average and makes money 82% of the
time; the worst 5% of outcomes lose more than about $27,252 (the P5).

> Side note: profit = cases sold × shelf price × 12 bottles × 0.5 + unsold cases × 60 − cases
> made × cost per case − 60,000, with cases sold = min(demand × (price / 24)^elasticity, cases
> made).

## 2. Which unknown matters most: the tornado

A tornado moves each unknown alone from its 10th to its 90th percentile, with the others at their
median, and sorts them by how much the profit swings.

**Desktop.** **Results → Tornado**, with **Output** `profit`.

```sh run
8ball tornado rose.8ball.yaml
# => demand_cases               -8,679.15     52,721.36     61,400.51
# => cost_per_case              59,999.41     15,491.35     44,508.07
```

Demand matters most: from its low to its high value the profit swings by about $61,401, from a
loss to a healthy profit. The cost per case is second (about $44,508). The price elasticity
swings nothing at all, because at the $24 reference price it has nothing to scale. It matters
only once you move the price, which is the next step. A tornado answers "which unknown matters
at the current plan"; it says nothing about a different plan.

## 3. Price and volume: the two-way decision table

A decision table simulates every combination of two decisions with the same random draws and
shows one statistic per cell.

**Desktop.** **Decisions → Decision table · 2D**: pick `shelf_price` and `cases_made`, the output
`profit` and the statistic.

```sh run
8ball decision-table --vars shelf_price,cases_made --output profit rose.8ball.yaml
# => 24          -4390.5194          19024.7108          29940.5735          25391.1447          12643.8418
# => best: {"cases_made":2000.0,"shelf_price":24.0} → 29940.5735
```

The best mean profit is the starting plan, $24 and 2,000 cases (about $29,941). Two neighbours
come close: $27 with 1,500 cases (about $28,023) and $24 with 2,500 (about $25,391). Too low a
price ($18) loses money at every volume; too many cases at a high price fill the closeout buyer's
truck. Now ask for the chance of a loss instead of the mean:

```sh run
8ball decision-table --vars shelf_price,cases_made --output profit --stat prob_below --threshold 0 --minimize rose.8ball.yaml
# => best: {"cases_made":1500.0,"shelf_price":24.0} → 0.1176
```

Making 1,500 cases at $24 cuts the chance of a loss from about 17.8% to about 11.8%, at about
$10,900 less average profit (about $19,025). That trade is the decision-maker's, not the model's:
show both tables.

## 4. When does it lose money: scenario discovery

Scenario discovery looks through the simulated trials for the simplest ranges of the unknowns in
which the outcome of interest (here a loss) is concentrated.

**Desktop.** **Decisions → Scenario discovery**: **Outcome** `profit`, **below**, 0, then
**Find scenarios**.

```sh run
8ball discover --output profit --below 0 rose.8ball.yaml
# => profit < 0 in 17.6% of 10000 trials
# => demand_cases < 1359.235245
# => cost_per_case > 85.114220
```

The launch loses money in 17.6% of the trials. Half of those losses (the coverage, 50%) happen
when demand at $24 is below about 1,360 cases and the cost per case is above about $85; and in
that box 99% of the trials lose money (the density). In plain words: **it loses money when demand
is weak and costs are not low.** That is the sentence for the decision-maker, and the two numbers
to watch: early orders against 1,360 cases, and the glass and grape quotes against $85 a case.

## 5. What if: named scenarios

A cool, wet summer would cut rosé demand by about a fifth; a glass shortage would raise the cost
per case by about $15. Add both as named scenarios: each overrides one assumption and keeps
everything else. Save the model again:

```yaml file=rose.8ball.yaml
schema: 8ball/v0
name: Rosé launch
description: Shelf price and cases for a new rosé through a distributor.
units:
  currency: USD
settings:
  trials: 5000
  seed: 11
inputs:
  reference_price: 24
  winery_share_of_shelf_price: 0.5
  closeout_price_per_case: 60
  launch_marketing: 60000
assumptions:
  demand_cases:
    label: Cases the market would buy at the $24 reference shelf price
    dist: { type: triangular, min: 800, mode: 1800, max: 3000 }
  price_elasticity:
    label: Price elasticity of demand
    dist: { type: uniform, min: -3.5, max: -2.0 }
  cost_per_case:
    label: Cost per case of 12 bottles ($)
    dist: { type: triangular, min: 70, mode: 85, max: 110 }
decisions:
  shelf_price: { type: continuous, min: 18, max: 30, step: 3, initial: 24 }
  cases_made: { type: integer, min: 1000, max: 3000, step: 500, initial: 2000 }
formulas:
  demand_at_price: demand_cases * (shelf_price / reference_price) ^ price_elasticity
  cases_sold: MIN(demand_at_price, cases_made)
  profit: cases_sold * shelf_price * 12 * winery_share_of_shelf_price + (cases_made - cases_sold) * closeout_price_per_case - cases_made * cost_per_case - launch_marketing
outputs:
  profit:
    label: Profit of the rosé launch ($)
    format: currency
    certainty: { min: 0 }
scenarios:
  cool_summer:
    description: A cool, wet summer cuts rosé demand by about a fifth.
    assumptions:
      demand_cases:
        dist: { type: triangular, min: 640, mode: 1440, max: 2400 }
  glass_shortage:
    description: A glass shortage raises the cost per case by about $15.
    assumptions:
      cost_per_case:
        dist: { type: triangular, min: 85, mode: 100, max: 125 }
```

**Desktop.** **Decisions → Scenarios** lists them; **Compare scenarios** runs the base and every
scenario with the same random numbers.

```sh run
8ball scenarios rose.8ball.yaml
# => mean                                29,941         8,313 (−21,628) *        −59.43 (−30,000) *
# => certainty                            82.2%          60.4% (-21.8%) *          56.0% (-26.2%) *
```

A cool summer cuts the average profit to about $8,313 and the chance of a profit to about 60%. A
glass shortage takes exactly $30,000 off every outcome ($15 on each of 2,000 cases), leaving the
launch at about break-even on average with a 56% chance of a profit. Because all three runs share
their random numbers, the differences are the scenarios' effect, not noise.

## 6. A short report for the decision-maker

Write the PDF report of the plan and the scenario comparison:

**Desktop.** **File → Export PDF…** for the plan; **Decisions → Scenarios → Export PDF…** for
the comparison.

```sh run
8ball report --pdf rose-report.pdf rose.8ball.yaml
# => wrote rose-report.pdf
8ball scenarios rose.8ball.yaml --pdf rose-scenarios.pdf
# => wrote rose-scenarios.pdf
```

The report has the profit's histogram, its statistics and certainty, and the contribution of each
unknown to the variance. Put a short note in front of it, with every number taken from the
outputs above:

> **Rosé launch: recommendation.** Launch at $24 a bottle with 2,000 cases. Expected profit about
> $30,000; an 82% chance of making money; in the worst 5% of outcomes a loss of $27,000 or more.
> Demand is the biggest unknown, then the cost per case. Half of the losses come when demand at $24
> is below about 1,360 cases and the cost is above $85 a case. A cool summer would cut the
> expected profit to about $8,000; a glass shortage would take it to break-even. If a loss must be
> less likely, make 1,500 cases: the chance of a loss falls from 18% to 12% and the expected profit
> to about $19,000.

## 7. Open the template

The `da-sensitivity-and-scenarios` template is this model with the scenarios and longer labels.

**Desktop.** Press **Templates**, choose **Decision analysis** and open **Decision analysis:
rosé launch sensitivity and scenarios**; then **Results → Tornado**, **Decisions → Decision table
· 2D**, **Decisions → Scenario discovery** and **Decisions → Scenarios** as above.

**Command line.**

```sh run
8ball tornado templates/da-sensitivity-and-scenarios.8ball.yaml
# => demand_cases               -8,679.15     52,721.36     61,400.51
8ball scenarios templates/da-sensitivity-and-scenarios.8ball.yaml
# => certainty                            82.2%          60.4% (-21.8%) *          56.0% (-26.2%) *
```

Replace the demand, elasticity and cost ranges, the distributor's share, the closeout price and
the scenarios with your own. The order of the steps is the point: find what matters, choose the
plan, find where it fails, test the stories people worry about, and write it down in numbers the
decision-maker can check. The header of the template has the hand check.
