# Tutorial: is a market test worth paying for?

A beverage brand has a new sparkling tea. It can launch it nationally now, not launch it, or
first pay for an 8-week market test in two cities and decide after seeing the result. In this
tutorial you draw that choice as a decision tree, find what perfect information would be worth,
add the imperfect test, and work out the most the test is worth paying for. Then you open the
`da-market-test-value` template. Plan for about 15 minutes. Part of
[Decision analysis](decision-analysis.md).

**What you need:** the `8ball` command (see [Getting started](getting-started.md)), run in a
folder that contains the 8ball `templates/` folder; or the desktop app (**Decisions → Tree**).

All numbers are illustrative assumptions in $ thousands: a national launch earns 2,000 over two
years if the market is strong and loses 1,000 if it is weak, and a strong market has a 40%
chance.

## 1. Launch or not: the smallest tree

A decision tree has three kinds of node: a **decision** (you choose an option), a **chance** node
(the world chooses a branch, with probabilities) and an **end** (a payoff). Save this as
`launch.8ball.yaml`:

```yaml file=launch.8ball.yaml
schema: 8ball/v0
name: Sparkling tea launch
inputs:
  profit_strong: 2000
  profit_weak: -1000
  prior_strong: 0.4
decision_tree:
  root: plan
  nodes:
    plan:
      decision:
        options:
          launch now: market
          do not launch: nothing
    market:
      chance:
        branches:
          - { p: prior_strong, child: strong }
          - { p: 1 - prior_strong, child: weak }
    strong: { end: { payoff: profit_strong } }
    weak: { end: { payoff: profit_weak } }
    nothing: { end: { payoff: 0 } }
```

Roll it back: 8ball averages each chance node over its branches and takes the best option at
each decision.

```sh run
8ball tree launch.8ball.yaml
# => value 200.0000
# => plan: launch now
# => market                                600.0000
```

Launching now is worth 200 on average (0.4 × 2,000 − 0.6 × 1,000), better than 0 for not
launching. The break-even line says launching stays best while a strong market's chance is at
least 1 in 3.

## 2. What would knowing the market be worth?

The last line is the **expected value of perfect information** (EVPI): 600. If someone could
tell you the market before you decide, you would launch only into a strong market and earn
0.4 × 2,000 = 800 on average instead of 200. The difference, 600, is the most any research about
the market can be worth. A real test is never perfect, so it is worth less.

> Side note: EVPI = E[max over options of the payoff, given the outcome] − max over options of
> E[payoff] = 800 − 200.

## 3. Add the market test

The test reads positive or negative. It is right 80% of the time: it reads positive in 80% of
strong markets and in 20% of weak ones. After a positive read a strong market is likelier; after a
negative one, less likely. The template `da-market-test-value` adds this to the tree: a third
option, **market test first** (cost 150), a chance node for the read and a launch-or-not decision
after each read, with the probabilities after each read computed by Bayes' rule.

> Side note: P(positive) = 0.4 × 0.8 + 0.6 × 0.2 = 0.44; P(strong | positive) = 0.32 / 0.44 ≈ 0.727;
> P(strong | negative) = 0.08 / 0.56 ≈ 0.143.

**Desktop.** Press **Templates**, choose **Decision analysis** and open **Decision analysis: is a
market test worth it? (decision tree, EVPI)**; then **Decisions → Tree**.

**Command line.**

```sh run
8ball tree templates/da-market-test-value.8ball.yaml
# => value 370.0000
# => plan: market test first
# => after_positive: launch
# => after_negative: do not launch
```

Test first, launch after a positive read, stop after a negative one: worth 370, against 200 for
launching now. After a positive read launching is worth about 1,032 (including the test's cost);
after a negative read stopping loses only the test's 150.

## 4. The most the test is worth paying for

The plan's 370 already pays 150 for the test. A free test would make it 520, which is 320 more
than launching now. That 320 is the **value of the test's imperfect information**, and the
break-even price of the test: pay up to 320 for it, not more. It is below the EVPI of 600, as it
must be: a test that is right 80% of the time is worth less than knowing.

> Side note: value with a free test = 0.44 × max(1,181.8, 0) + 0.56 × max(−571.4, 0) = 520;
> 520 − 200 = 320.

Two things to read with care in the tree's output:

- **EVPI table.** The template's EVPI lines are measured against its best plan (370), and the tree
  treats the launch-now market (`market`) and the market after a test as separate uncertainties.
  Its `market` line asks: told the launch-now market is strong, launch now (2,000); told it is
  weak, still run the test as if its market could differ (370). That gives
  0.4 × 2,000 + 0.6 × 370 − 370 = 652, not the EVPI of 600 from step 2. Use the launch-or-not
  tree for EVPI, as you did.
- **Break-even lines.** `P(market → strong)` sweeps only the launch-now branch: launching now would
  beat the test plan only if a strong market's chance were above about 0.457 with the test's reads
  unchanged.

## 5. Use it for your own launch

Replace the profits, the prior and the test's two accuracies in the template's `inputs` with
your own. Then ask: is the test's break-even price above its cost? If the test were more
accurate (90% instead of 80%), how much more would it be worth? Its value can never pass the EVPI.
The header of the template has the whole hand check.
