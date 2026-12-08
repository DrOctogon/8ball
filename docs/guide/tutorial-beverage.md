# Tutorial: a functional drink launch, go or no-go

This tutorial builds a small model of a functional drink launch from scratch, runs it, reads the
certainty and percentiles, finds the assumption that matters most with a tornado chart, makes a
go/no-go call, and then compares the answer with the full `beverage-retail-launch` template.
Each step is described for the desktop app first, then as the equivalent CLI command. Every
number is an illustrative assumption for a small US brand; the model treats the drink's
functional ingredients only as a cost and makes no health claim.

The question: a grocery chain offers a national listing in 2,500 stores for a four-flavour set
of adaptogen sparkling drinks. The brand pays a $150 slotting fee per store and $500,000 of
launch marketing. Will the listing make money over its first two years on shelf?

## 1. Start a blank model

Desktop: on the welcome screen press **New blank model** (or **File → New blank model**). The
model opens on the **Sheet** tab with an example input `price`, assumption `units` and formula
`revenue`; delete the three rows with the **×** at the end of each row. The **YAML** tab shows
the same model as text.

CLI: there is no `new` command; write the model file in any text editor. The finished file is
in step 5.

## 2. Inputs: the numbers you know

Desktop: on the **Sheet**, press **+ Input** once per row and enter the name and value:

| Name | Value | Meaning |
|---|---|---|
| `stores` | 2500 | stores in the national listing |
| `net_price` | 1.275 | per can to the brand, after distributor margin and trade spend |
| `slotting_per_store` | 150 | slotting fee for the set, per store |
| `marketing` | 500000 | launch marketing over two years |
| `weeks` | 104 | two years on shelf |

CLI: the `inputs:` section of the file.

```yaml snippet
inputs:
  stores: 2500
  net_price: 1.275
  slotting_per_store: 150
  marketing: 500000
  weeks: 104
```

## 3. Assumptions: the numbers you do not know

The brand does not know its velocity (units sold per store per week, all four flavours
together) or exactly what a can will cost. Each becomes an assumption with a distribution.

Desktop: press **+ Assumption**, type `velocity` and press Enter. In the **Define assumption
velocity** panel choose **Lognormal** with **Mean** 8 and **Std. dev.** 3 (velocity cannot be
negative, and a few launches sell far better than most) and press **Apply**. Add `cost_per_can`
the same way as a **Triangular**: **Minimum** 0.65, **Likeliest** 0.70, **Maximum** 0.80.

CLI:

```yaml snippet
assumptions:
  velocity:
    label: Units per store per week
    dist: { type: lognormal, mean: 8, sd: 3 }
  cost_per_can:
    label: Cost per can (liquid, ingredients, can, co-packing, freight)
    dist: { type: triangular, min: 0.65, mode: 0.70, max: 0.80 }
```

## 4. A formula and an output

Profit over two years = stores × velocity × weeks × (net price − cost per can) − slotting −
marketing.

Desktop: press **+ Formula**, name it `profit` and enter the expression below. Then press the
◆ button on the `profit` row (**Track as a forecast**): a tracked formula is an output, and
only outputs are summarised after a run.

CLI: a `formulas:` entry and an `outputs:` entry. `certainty: { min: 0 }` asks for the chance
that profit is at least zero.

```yaml snippet
formulas:
  profit: stores * velocity * weeks * (net_price - cost_per_can) - stores * slotting_per_store - marketing

outputs:
  profit:
    label: Two-year profit of the national listing
    format: currency
    certainty: { min: 0 }
```

## 5. The whole model

Desktop: open the **YAML** tab and make it read like the text below: the **Sheet** does not set
the name, description, labels, currency format, certainty range or the `settings:` seed (the
seed makes your numbers match the ones in this tutorial). Then **File → Save as…** and name it
`drink-launch.8ball.yaml`.

CLI: save this as `drink-launch.8ball.yaml` and check it. `--strict` turns warnings (for
example an assumption no output uses) into failures.

```yaml file=drink-launch.8ball.yaml
schema: 8ball/v0
name: Drink launch (tutorial)
description: Two-year profit of a national listing for a functional drink, from velocity and can cost.
units:
  currency: USD

settings:
  trials: 5000
  seed: 7

inputs:
  stores: 2500               # stores in the national listing
  net_price: 1.275           # per can to the brand, after distributor margin and trade spend
  slotting_per_store: 150    # slotting fee for the four-flavour set, per store
  marketing: 500000          # launch marketing over two years
  weeks: 104                 # two years on shelf

assumptions:
  velocity:
    label: Units per store per week
    dist: { type: lognormal, mean: 8, sd: 3 }
  cost_per_can:
    label: Cost per can (liquid, ingredients, can, co-packing, freight)
    dist: { type: triangular, min: 0.65, mode: 0.70, max: 0.80 }

formulas:
  profit: stores * velocity * weeks * (net_price - cost_per_can) - stores * slotting_per_store - marketing

outputs:
  profit:
    label: Two-year profit of the national listing
    format: currency
    certainty: { min: 0 }
```

```sh run
8ball validate --strict drink-launch.8ball.yaml
# => drink-launch.8ball.yaml: ok
```

## 6. Run it

Desktop: press **Run simulation**. The **Results** group opens on **Distribution**.

CLI: the seed in `settings:` makes the run repeatable (the same seed gives the same numbers).

```sh run
8ball run drink-launch.8ball.yaml
# => 5000 trials
# => mean            280,624.62
```

## 7. Read the certainty and the percentiles

Desktop: in **Results → Distribution**, the certainty range is set from the model's
`certainty: { min: 0 }` (minimum 0, maximum +∞); the big number next to it is the **certainty**,
the share of trials with a profit of at least zero. The statistics below the histogram list
**Mean**, **Median**, **P5** and **P95**. Change the range minimum to test another target, for
example 250000.

CLI: the same numbers are in the run output.

```sh run
8ball run drink-launch.8ball.yaml
# => certainty P(0 ≤ x ≤ +inf) = 72.08%
# => P5             -273,246.48
# => P95           1,076,003.99
```

How to read them: the mean two-year profit is about $281,000, but the listing loses money in
about 28% of trials (certainty 72%). One launch in twenty loses more than about $273,000 (P5),
and one in twenty makes more than about $1.08M (P95). The median ($213,000) is below the mean:
a few very strong launches pull the mean up.

## 8. Sensitivity: the tornado chart

Desktop: **Results → Tornado**. Each assumption moves alone from its 10th to its 90th
percentile while the others stay at their median; the longest bar matters most.

CLI:

```sh run
8ball tornado drink-launch.8ball.yaml
# => velocity
# => cost_per_can
```

Velocity swings two-year profit from about −$188,000 to about +$866,000; the can cost moves it
by about $163,000. The `run` output's variance split says the same: velocity carries about 97%
of the uncertainty. Better can prices would not change the answer much; knowing the velocity
would.

## 9. The go/no-go call

Write the rule down before reading the result. Here: go if the chance of making money is at
least 80% and a bad case (P5) loses less than $250,000. The model says 72% and −$273,000, so on
this model the answer is **no-go for a national listing now**. Because velocity dominates, the
next question is how to learn it before paying for 2,500 stores.

## 10. Compare with the full template

`beverage-retail-launch` asks the same question with what the small model leaves out: velocity
depends on how strong the market is, the chain delists the set at a 26-week review if it sells
fewer than 6 units per store per week (and charges for pulling it back), and the brand can
launch in one region first and decide on national after the regional read.

Desktop: **Templates** (toolbar) → **Beverage: functional drink retail launch (region first or
national, decision tree)**, then **Decisions → Tree**.

CLI:

```sh run
8ball tree templates/beverage-retail-launch.8ball.yaml --seed 7
# => plan: region first
# => after_positive: go national
# => after_negative: stop
```

The template agrees with the small model that national now is too risky (its certainty
equivalent is about −$163,000), and adds the better alternative: launch in one region, go
national only after a positive read, stop after a negative one (certainty equivalent about
$59,000). Its header explains the numbers; `8ball run` on the template shows the profit per
kind of market and how often each is delisted.

```sh run
8ball run templates/beverage-retail-launch.8ball.yaml --seed 7
# => delisted_moderate
```

The other functional beverage templates (co-packer or own canning line, kombucha shelf life and
the 0.5% ABV rule, ingredient cost risk, a DTC subscription) are listed in
[build a model](build-a-model.md#functional-beverage-templates).
