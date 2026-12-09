# Tutorial: fixed grape contract or the spot market?

A winery needs 200 tons of Cabernet Sauvignon grapes for next vintage. It can sign a fixed-price
contract with a grower now, buy everything on the spot market at harvest, or contract half and
buy half at harvest. The spot market is cheaper on average but much dearer in a short crop. In
this tutorial you roll the choice back on expected value, then on a **certainty equivalent**
that counts how much a bad year hurts, and watch the answer change with the winery's risk
tolerance. Then you open the `da-grape-contract-risk-attitude` template. Plan for 15 to 20
minutes. Part of [Decision analysis](decision-analysis.md).

**What you need:** the `8ball` command (see [Getting started](getting-started.md)), run in a
folder that contains the 8ball `templates/` folder; or the desktop app (**Decisions → Tree**).

All numbers are illustrative assumptions in $ thousands. The vintage earns 900 before paying for
grapes. The contract costs 2.2 a ton (440 for 200 tons). At harvest the spot price is 1.5 a ton
in a glut (30% chance), 2.0 in a normal year (50%) and 3.0 in a short crop (20%).

## 1. On average, the spot market wins

Each option's profit is 900 less what the grapes cost:

| Option | Glut (30%) | Normal (50%) | Short crop (20%) | Average |
|---|---|---|---|---|
| Fixed contract | 460 | 460 | 460 | 460 |
| Spot market | 600 | 500 | 300 | 490 |
| Half and half | 530 | 480 | 380 | 475 |

Save the choice as a decision tree in `grapes.8ball.yaml`: a decision with three options, and a
chance node for the harvest under each option that depends on it.

```yaml file=grapes.8ball.yaml
schema: 8ball/v0
name: Grapes for next vintage
decision_tree:
  root: buy
  criterion: expected_value
  nodes:
    buy:
      decision:
        options:
          fixed contract: contract
          spot market: spot
          half and half: half
    contract: { end: { payoff: 460 } }
    spot:
      chance:
        branches:
          - { p: 0.3, child: spot_glut }
          - { p: 0.5, child: spot_normal }
          - { p: 0.2, child: spot_short }
    half:
      chance:
        branches:
          - { p: 0.3, child: half_glut }
          - { p: 0.5, child: half_normal }
          - { p: 0.2, child: half_short }
    spot_glut: { end: { payoff: 600 } }
    spot_normal: { end: { payoff: 500 } }
    spot_short: { end: { payoff: 300 } }
    half_glut: { end: { payoff: 530 } }
    half_normal: { end: { payoff: 480 } }
    half_short: { end: { payoff: 380 } }
```

```sh run
8ball tree grapes.8ball.yaml
# => expected value · value 490.0000
# => buy: spot market
```

On **expected value** (the probability-weighted average) the spot market is best: 490, against
475 for half and half and 460 for the contract. But "on average" means over many vintages. The
winery lives through one vintage at a time, and in a short crop the spot market leaves it 160
worse off than the contract.

## 2. A certainty equivalent: what the gamble is worth to you

Ask the owner: "Instead of buying on the spot market, what sure profit would you accept?" If the
answer is 450, the spot market's **certainty equivalent** is 450 for this owner, below its
average of 490. The gap of 40 is the price the owner would pay to avoid the risk. A certainty
equivalent is never above the average, and it falls further the wider the gamble's spread and
the more a bad year hurts.

8ball computes certainty equivalents from one number, the **risk tolerance** R, in the same
units as the payoffs. R is roughly the largest amount for which you would take a 50-50 bet of
winning R or losing R/2. A small family winery for which a 300 swing in a vintage's profit is
serious has a small R; a group that can absorb it has a large R.

> Side note: with exponential utility, a gamble's certainty equivalent is
> −R × ln(Σ p × e^(−payoff / R)). For the spot market at R = 150:
> −150 × ln(0.3 e^(−4) + 0.5 e^(−10/3) + 0.2 e^(−2)) ≈ 448.17.

## 3. Roll back at three risk tolerances

Change the tree's criterion from `expected_value` to a certainty equivalent with R = 150, and
save the tree as `grapes-150.8ball.yaml`:

```yaml file=grapes-150.8ball.yaml
schema: 8ball/v0
name: Grapes for next vintage, risk tolerance 150
decision_tree:
  root: buy
  criterion: { certainty_equivalent: { risk_tolerance: 150 } }
  nodes:
    buy:
      decision:
        options:
          fixed contract: contract
          spot market: spot
          half and half: half
    contract: { end: { payoff: 460 } }
    spot:
      chance:
        branches:
          - { p: 0.3, child: spot_glut }
          - { p: 0.5, child: spot_normal }
          - { p: 0.2, child: spot_short }
    half:
      chance:
        branches:
          - { p: 0.3, child: half_glut }
          - { p: 0.5, child: half_normal }
          - { p: 0.2, child: half_short }
    spot_glut: { end: { payoff: 600 } }
    spot_normal: { end: { payoff: 500 } }
    spot_short: { end: { payoff: 300 } }
    half_glut: { end: { payoff: 530 } }
    half_normal: { end: { payoff: 480 } }
    half_short: { end: { payoff: 380 } }
```

```sh run
8ball tree grapes-150.8ball.yaml
# => certainty equivalent (risk_tolerance 150.0) · value 465.0902
# => buy: half and half
# => spot                    chance          448.1684      490.0000
```

At R = 150 the spot market is worth only about 448.17 to the winery: less than the contract's
sure 460. Half and half is worth about 465.09 and wins. Its spread is half the spot market's, so
it loses less to risk, and it keeps part of the spot market's lower average price.

Now a more cautious owner, R = 75, in `grapes-75.8ball.yaml`:

```yaml file=grapes-75.8ball.yaml
schema: 8ball/v0
name: Grapes for next vintage, risk tolerance 75
decision_tree:
  root: buy
  criterion: { certainty_equivalent: { risk_tolerance: 75 } }
  nodes:
    buy:
      decision:
        options:
          fixed contract: contract
          spot market: spot
          half and half: half
    contract: { end: { payoff: 460 } }
    spot:
      chance:
        branches:
          - { p: 0.3, child: spot_glut }
          - { p: 0.5, child: spot_normal }
          - { p: 0.2, child: spot_short }
    half:
      chance:
        branches:
          - { p: 0.3, child: half_glut }
          - { p: 0.5, child: half_normal }
          - { p: 0.2, child: half_short }
    spot_glut: { end: { payoff: 600 } }
    spot_normal: { end: { payoff: 500 } }
    spot_short: { end: { payoff: 300 } }
    half_glut: { end: { payoff: 530 } }
    half_normal: { end: { payoff: 480 } }
    half_short: { end: { payoff: 380 } }
```

```sh run
8ball tree grapes-75.8ball.yaml
# => certainty equivalent (risk_tolerance 75.0) · value 460.0000
# => buy: fixed contract
# => spot                    chance          406.9599      490.0000
```

The contract wins with its sure 460. Half and half drops to about 454.08 and the spot market to
about 406.96: for this owner a short crop weighs so much that the spot market's average of 490
is worth about 83 less than it looks.

And a group that can absorb a bad vintage, R = 500, in `grapes-500.8ball.yaml`:

```yaml file=grapes-500.8ball.yaml
schema: 8ball/v0
name: Grapes for next vintage, risk tolerance 500
decision_tree:
  root: buy
  criterion: { certainty_equivalent: { risk_tolerance: 500 } }
  nodes:
    buy:
      decision:
        options:
          fixed contract: contract
          spot market: spot
          half and half: half
    contract: { end: { payoff: 460 } }
    spot:
      chance:
        branches:
          - { p: 0.3, child: spot_glut }
          - { p: 0.5, child: spot_normal }
          - { p: 0.2, child: spot_short }
    half:
      chance:
        branches:
          - { p: 0.3, child: half_glut }
          - { p: 0.5, child: half_normal }
          - { p: 0.2, child: half_short }
    spot_glut: { end: { payoff: 600 } }
    spot_normal: { end: { payoff: 500 } }
    spot_short: { end: { payoff: 300 } }
    half_glut: { end: { payoff: 530 } }
    half_normal: { end: { payoff: 480 } }
    half_short: { end: { payoff: 380 } }
```

```sh run
8ball tree grapes-500.8ball.yaml
# => certainty equivalent (risk_tolerance 500.0) · value 478.4778
# => buy: spot market
# => half                    chance          472.1953      475.0000
```

The spot market is back on top at about 478.48, close to its average of 490: the larger R, the
closer every certainty equivalent comes to the average, and expected value is the limit for a
very large R.

| Risk tolerance R | 75 | 150 | 500 |
|---|---|---|---|
| Spot market | 406.96 | 448.17 | 478.48 |
| Half and half | 454.08 | 465.09 | 472.20 |
| Fixed contract | 460.00 | 460.00 | 460.00 |
| Best | contract | half and half | spot market |

## 4. Where the choice flips

Between those risk tolerances the answer changes twice:

- **R ≈ 102.1.** Below it the contract is best; at it, half and half's certainty equivalent
  reaches the contract's 460.
- **R ≈ 301.1.** Above it the spot market is best; at it, the spot market and half and half are
  both worth about 470.26.

So the question to bring to the owner is not "what is R exactly?" but "is a 50-50 bet of winning
100 or losing 50 acceptable? And of winning 300 or losing 150?" Roughly: yes to neither, the
contract; yes to the first only, half and half; yes to both, the spot market. The spot market alone would match
the contract at R ≈ 204.2, but by then half and half is already better than both.

> Side note: a break-even R solves CE(option A, R) = CE(option B, R); for half and half against
> the contract, −R × ln(0.3 e^(−530/R) + 0.5 e^(−480/R) + 0.2 e^(−380/R)) = 460 at R ≈ 102.1.

## 5. Open the template

The `da-grape-contract-risk-attitude` template is this tree with its payoffs computed from the
tonnage, margin, contract price and spot prices, at R = 500, and a `spot_price` assumption so
that a simulation shows each option's profit distribution.

**Desktop.** Press **Templates**, choose **Decision analysis** and open **Decision analysis:
grape contract or spot market (risk attitude)**; then **Decisions → Tree**. Change **Risk
tolerance** to 75 or 150 and the tree rolls back again; the **Criterion** list switches between
**Certainty equivalent (exponential utility)** and **Expected value**.

**Command line.**

```sh run
8ball tree templates/da-grape-contract-risk-attitude.8ball.yaml
# => value 478.4778 · expected value 490.0000
# => buy: spot market
```

Replace the margin, the prices, their probabilities and the risk tolerance in the template with
your own, and look for the break-evens in your numbers: if your R sits close to one, half and
half (or another split) is the robust choice. The template's header has the whole hand check.
