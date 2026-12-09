# Tutorial: pilot first, or commit now?

A kombucha brand can launch nationally now, or pilot in one region first. At month 6 the
pilot's sales read good or poor and the brand chooses: go national, extend the pilot to a second
region, or stop. If it extends, a second, more accurate read at month 12 decides between national
and stop. In this tutorial you value committing now, add the pilot and its month-6 decision, see
when waiting is not worth it, and add the month-12 stage. The difference between the staged plan
and committing now is the **value of the option** to learn and stop. Then you open the
`da-kombucha-pilot-options` template. Plan for 15 to 20 minutes. Part of
[Decision analysis](decision-analysis.md).

**What you need:** the `8ball` command (see [Getting started](getting-started.md)), run in a
folder that contains the 8ball `templates/` folder; or the desktop app (**Decisions → Tree**).
If decision trees are new to you, do [tutorial A](tutorial-da-decision-trees.md) first.

All numbers are illustrative assumptions in $ thousands over two years: a national launch earns
3,000 in a strong market and loses 1,200 in a weak one, and a strong market has a 35% chance.

## 1. Commit now

Save the launch-or-not choice as `kombucha.8ball.yaml`:

```yaml file=kombucha.8ball.yaml
schema: 8ball/v0
name: Kombucha launch, commit now
inputs:
  national_now_strong: 3000
  national_now_weak: -1200
  prior_strong: 0.35
decision_tree:
  root: start
  nodes:
    start:
      decision:
        options:
          national now: market_now
          do not launch: nothing
    market_now:
      chance:
        branches:
          - { p: prior_strong, child: now_strong }
          - { p: 1 - prior_strong, child: now_weak }
    now_strong: { end: { payoff: national_now_strong } }
    now_weak: { end: { payoff: national_now_weak } }
    nothing: { end: { payoff: 0 } }
```

```sh run
8ball tree kombucha.8ball.yaml
# => value 270.0000
# => start: national now
# => market_now                            780.0000
```

Launching now is worth 270 on average, better than 0 for not launching, but it loses 1,200 in
two markets out of three. Knowing the market in advance would be worth 780 (the EVPI line): you
would launch only into a strong market. That is the most any way of learning about the market,
a pilot included, can add.

## 2. Pilot first, decide at month 6

The pilot costs 150 net and takes six months. Its month-6 read is right 75% of the time: it reads
good in 75% of strong markets and in 25% of weak ones. Waiting also costs profit: going national
at month 6 into a strong market earns 2,800 instead of 3,000. After the read the brand chooses
again, so the tree has a decision after each read. The probabilities after each read come from
Bayes' rule in the model's `formulas`. Save this as `pilot.8ball.yaml`:

```yaml file=pilot.8ball.yaml
schema: 8ball/v0
name: Kombucha launch, pilot first
inputs:
  national_now_strong: 3000
  national_now_weak: -1200
  national_m6_strong: 2800
  national_m6_weak: -1200
  pilot_cost: 150
  prior_strong: 0.35
  accuracy_m6: 0.75
formulas:
  p_good_m6: prior_strong * accuracy_m6 + (1 - prior_strong) * (1 - accuracy_m6)
  strong_after_good: prior_strong * accuracy_m6 / p_good_m6
  strong_after_poor: prior_strong * (1 - accuracy_m6) / (1 - p_good_m6)
decision_tree:
  root: start
  nodes:
    start:
      decision:
        options:
          pilot one region: read_m6
          national now: market_now
          do not launch: nothing
    market_now:
      chance:
        branches:
          - { p: prior_strong, child: now_strong }
          - { p: 1 - prior_strong, child: now_weak }
    read_m6:
      chance:
        branches:
          - { p: p_good_m6, child: month6_good }
          - { p: 1 - p_good_m6, child: month6_poor }
    month6_good:
      decision:
        options: { go national: m6_market_good, stop: stop_m6 }
    month6_poor:
      decision:
        options: { go national: m6_market_poor, stop: stop_m6 }
    m6_market_good:
      chance:
        branches:
          - { p: strong_after_good, child: m6_strong }
          - { p: 1 - strong_after_good, child: m6_weak }
    m6_market_poor:
      chance:
        branches:
          - { p: strong_after_poor, child: m6_strong }
          - { p: 1 - strong_after_poor, child: m6_weak }
    now_strong: { end: { payoff: national_now_strong } }
    now_weak: { end: { payoff: national_now_weak } }
    nothing: { end: { payoff: 0 } }
    m6_strong: { end: { payoff: national_m6_strong - pilot_cost } }
    m6_weak: { end: { payoff: national_m6_weak - pilot_cost } }
    stop_m6: { end: { payoff: -pilot_cost } }
```

```sh run
8ball tree pilot.8ball.yaml
# => value 390.0000
# => start: pilot one region
# => month6_good: go national
# => month6_poor: stop
```

The pilot plan is worth 390, against 270 for committing now. The read is good 42.5% of the time,
and then a strong market's chance rises to about 62% and going national is worth about 1,120.6
(after the pilot's cost). After a poor read the chance falls to about 15%; national would be worth
about −741.3, so the brand stops and loses only the pilot's 150.

> Side note: P(good) = 0.35 × 0.75 + 0.65 × 0.25 = 0.425; P(strong | good) = 0.2625 / 0.425 ≈
> 0.618; value = 0.425 × 1,120.6 + 0.575 × (−150) = 390.

The 120 difference is the value of the option to stop. In a weak market the read is poor three
times in four, and the brand then loses the pilot's 150 instead of 1,200. Against that, it pays
for the pilot in every market, earns 200 less in a strong one and misses a strong market after a
wrong poor read; the avoided losses outweigh these costs by 120. The pilot pays for itself while it costs less than 270:
a free pilot would make the plan worth 540, which is 270 more than committing now.

## 3. When waiting is not worth it

Suppose the brand is much surer of the market: a strong market's chance is 60%, not 35%. Change
`prior_strong` and save the model as `pilot-confident.8ball.yaml`:

```yaml file=pilot-confident.8ball.yaml
schema: 8ball/v0
name: Kombucha launch, pilot first, confident market
inputs:
  national_now_strong: 3000
  national_now_weak: -1200
  national_m6_strong: 2800
  national_m6_weak: -1200
  pilot_cost: 150
  prior_strong: 0.6
  accuracy_m6: 0.75
formulas:
  p_good_m6: prior_strong * accuracy_m6 + (1 - prior_strong) * (1 - accuracy_m6)
  strong_after_good: prior_strong * accuracy_m6 / p_good_m6
  strong_after_poor: prior_strong * (1 - accuracy_m6) / (1 - p_good_m6)
decision_tree:
  root: start
  nodes:
    start:
      decision:
        options:
          pilot one region: read_m6
          national now: market_now
          do not launch: nothing
    market_now:
      chance:
        branches:
          - { p: prior_strong, child: now_strong }
          - { p: 1 - prior_strong, child: now_weak }
    read_m6:
      chance:
        branches:
          - { p: p_good_m6, child: month6_good }
          - { p: 1 - p_good_m6, child: month6_poor }
    month6_good:
      decision:
        options: { go national: m6_market_good, stop: stop_m6 }
    month6_poor:
      decision:
        options: { go national: m6_market_poor, stop: stop_m6 }
    m6_market_good:
      chance:
        branches:
          - { p: strong_after_good, child: m6_strong }
          - { p: 1 - strong_after_good, child: m6_weak }
    m6_market_poor:
      chance:
        branches:
          - { p: strong_after_poor, child: m6_strong }
          - { p: 1 - strong_after_poor, child: m6_weak }
    now_strong: { end: { payoff: national_now_strong } }
    now_weak: { end: { payoff: national_now_weak } }
    nothing: { end: { payoff: 0 } }
    m6_strong: { end: { payoff: national_m6_strong - pilot_cost } }
    m6_weak: { end: { payoff: national_m6_weak - pilot_cost } }
    stop_m6: { end: { payoff: -pilot_cost } }
```

```sh run
8ball tree pilot-confident.8ball.yaml
# => value 1320.0000
# => start: national now
# => month6_poor: go national
```

Now committing now is worth 1,320 and the pilot plan only 1,050. Even after a poor read the brand
would still go national, so the pilot would never change what it does: it would only cost 150 and
six months of profit. An option to stop is worth something only if you might use it. Waiting pays
when the market is genuinely in doubt, when the read is accurate enough to change your mind, and
when the delay and the pilot are cheap against the loss they can avoid.

## 4. A second stage at month 12

The template adds the third choice at month 6: **extend to a second region** for another 200,
with a month-12 read that is right 90% of the time, then national (2,600 in a strong market, a
year later) or stop.

**Desktop.** Press **Templates**, choose **Decision analysis** and open **Decision analysis:
kombucha pilot with expand-or-stop options (staged)**; then **Decisions → Tree**. The
outlined tree highlights the optimal path and marks the chosen option at every decision with ★.

**Command line.**

```sh run
8ball tree templates/da-kombucha-pilot-options.8ball.yaml
# => value 421.2500
# => month6_good: go national
# => month6_poor: extend to a second region
# => month12_poor_good: go national
# => month12_poor_poor: stop
```

The staged plan: pilot; go national after a good first read; after a poor one, extend, then go
national if the second read is good and stop if not. It is worth 421.25:

- After a good first read nothing changes: going national now (about 1,120.6) beats extending
  (about 1,049.4), because the market already looks strong and waiting costs profit.
- After a poor first read, extending is worth about −95.7 against −150 for stopping. A poor read
  is wrong sometimes: the second read comes back good in about 13% of all cases (the `P(reach)`
  of `month12_poor_good`, 0.1275), a strong market's chance is then back to about 62% and
  national is worth about 797.1.

## 5. The value of the option

| Plan | Value |
|---|---|
| Commit now | 270 |
| Pilot, decide at month 6 | 390 |
| Pilot, decide at months 6 and 12 | 421.25 |
| Perfect information (upper limit) | 1,050 |

The staged plan is worth 151.25 more than committing now: that is the value of the option to
learn and stop. The month-12 stage adds 31.25 of it. Perfect information would add 780, so the
pilot captures about a fifth of what knowing the market would be worth.

The template's EVPI table is measured against its best plan (421.25) and treats each chance node
as a separate uncertainty, so its `market_now` line is not the 780 of step 1; use the commit-now
tree for that, as you did.

## 6. Use it for your own launch

Replace the profits, the prior, the reads' accuracies and the pilot's costs in the template's
`inputs` with your own. Then ask: would a poor first read change what you do? If not, the pilot
is not worth its cost. How much would a more accurate first read add? Its value can never pass
the EVPI. The header of the template has the whole hand check.
