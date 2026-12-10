# Tutorial: should a winery pay for frost protection?

A spring frost after bud break can take a large part of a vineyard's crop. Wind machines protect
the vines on most frost nights, but they cost money every year, frost or no frost. In this
tutorial you build a small model of that decision from scratch, run it, read the results, find
out which assumption matters most, make the decision, and then compare your model with the full
`winery-frost-yield-risk` template, which counts frost nights in 30 years of NASA weather data.

Each step shows the desktop app first and then the same step on the command line. The command
blocks are run by the documentation tests, so their output is the output you will see. Plan for
about 20 minutes.

**What you need:** the desktop app, or the `8ball` command built from a source checkout (see
[Getting started](getting-started.md)). Run the commands in a folder that contains the 8ball
`templates/` folder, for example the repository root.

The numbers in the model are illustrative assumptions for a 40-acre block of Cabernet Sauvignon
on the Napa Valley floor; replace them with your own.

## 1. Start a blank model

**Desktop.** On the welcome screen press **New blank model** (later: **File → New blank model**,
or **Templates → Start from a blank model**). The **Sheet** tab shows an example with an input
`price`, an assumption `units` and a formula `revenue`. Delete the three rows with the **×** at the
end of each row.

**Command line.** A model is a YAML file; you write it in the steps below and save it as
`frost-protection.8ball.yaml`.

## 2. Add the inputs

Inputs are numbers you know (or decide). This model has two:

- `crop_value`: what the block's grapes are worth in a normal year: 40 acres × 3.5 tons an acre ×
  $7,500 a ton = **$1,050,000**.
- `protection_cost_per_year`: four wind machines (one for about 10 acres) at $45,000 installed,
  spread over a 15-year life at 8% a year (about $21,000 a year), plus about $7,000 a year for
  maintenance and running: **$28,000**.

**Desktop.** Under **Inputs** press **+ Input**, type `crop_value` and press Enter; type
`1050000` in its value cell and press Enter. Do the same for `protection_cost_per_year` with
`28000`.

## 3. Add the assumptions

Assumptions are the numbers you do not know; each one gets a distribution.

- `frost_loss_share`: the share of the crop lost to frost in a year without protection. Most
  years lose nothing or little; a bad year can lose a fifth of the crop. A **triangular**
  distribution with minimum 0, most likely 0.02 (2%) and maximum 0.20 (20%) says that; its mean is
  about 7.3%.
- `protection_efficacy`: the share of that loss the wind machines avoid. They work well on calm,
  clear nights (radiation frost) and little in a windy freeze: a **BetaPERT** with minimum 0.5,
  most likely 0.8 and maximum 0.95.

**Desktop.** Under **Assumptions** press **+ Assumption**, type `frost_loss_share` and press
Enter. The **Define assumption frost_loss_share** panel opens: choose **Triangular**, enter
**Minimum** `0`, **Likeliest** `0.02`, **Maximum** `0.2`, and as **Label** "Share of the crop lost
to spring frost in a year without protection"; press **Apply**. Add `protection_efficacy` the same
way with **BetaPERT**, `0.5`, `0.8` and `0.95`.

## 4. Add the formula and the output

The formula says what one year of protection is worth: the loss it avoids less its cost.

```text
net_benefit = crop_value × frost_loss_share × protection_efficacy − protection_cost_per_year
```

**Desktop.** Under **Formulas** press **+ Formula**, type `net_benefit` and press Enter, then type
`crop_value * frost_loss_share * protection_efficacy - protection_cost_per_year` in its formula
cell. Press the **◆** at the start of the row (**Track as a forecast**) to make `net_benefit` an
output: the results will show its distribution.

**The model file.** Open the **YAML** tab to see the model as a file. Add a label, the currency
format and the certainty range (the chance that the net benefit is at least 0) to the output,
so that it reads like this:

```yaml file=frost-protection.8ball.yaml
schema: 8ball/v0
name: Frost protection
inputs:
  crop_value: 1050000
  protection_cost_per_year: 28000
assumptions:
  frost_loss_share:
    label: Share of the crop lost to spring frost in a year without protection
    dist: { type: triangular, min: 0, mode: 0.02, max: 0.20 }
  protection_efficacy:
    label: Share of the frost loss the wind machines avoid
    dist: { type: beta_pert, min: 0.5, mode: 0.8, max: 0.95 }
formulas:
  net_benefit: crop_value * frost_loss_share * protection_efficacy - protection_cost_per_year
outputs:
  net_benefit:
    label: Net benefit of frost protection in a year
    format: currency
    certainty: { min: 0 }
```

**Desktop.** Save it with **File → Save as…** as `frost-protection.8ball.yaml`.

**Command line.** Save the block above as `frost-protection.8ball.yaml` and check it:

```sh run
8ball validate --strict frost-protection.8ball.yaml
# => frost-protection.8ball.yaml: ok
```

## 5. Run the simulation

A run draws both assumptions 1,000 times (the default number of trials) and computes the net
benefit for each draw. The seed fixes the random numbers, so the same model and seed give the
same results.

**Desktop.** Open **Run settings ▾** and enter **Seed** `7`, then press **▶ Run**.

**Command line.**

```sh run
8ball run --seed 7 frost-protection.8ball.yaml
# => certainty P(0 ≤ x ≤ +inf) = 76.20%
```

## 6. Read the results

**Desktop.** Open **Results → Distribution**. The **From** field already holds `0` (the model's
certainty range) and the big number next to it is the **certainty**: **76.20%**. Below are the
statistics: **Mean** about $32,000, **P5** about −$16,500, **P95** about $103,600.

How to read them:

- **Certainty 76%**: in about three years out of four the machines save more than they cost.
- **Mean $32,000**: on average a year of protection is worth $32,000 more than it costs. This is
  the number that adds up over the machines' life.
- **P5 −$16,500 and P95 $103,600**: in the worst 5% of years protection costs more than about
  $16,500 beyond what it saves, but never more than its $28,000 yearly cost (a year with no frost);
  in the best 5% it saves more than $100,000. The downside is small and capped, the upside large.
- The sensitivity printed under the statistics (**Sensitivity**, contribution to variance) gives
  about 98% to `frost_loss_share`.

## 7. Find the assumption that matters: the tornado

A tornado chart moves one assumption at a time from its 10th to its 90th percentile, with the
others at their median, and shows how far the output swings.

**Desktop.** Open **Results → Tornado** and choose the **Output** `net_benefit`.

**Command line.**

```sh run
8ball tornado frost-protection.8ball.yaml
# => frost_loss_share
# => 98,391.43
```

The `frost_loss_share` bar swings the net benefit by about $98,000 (from about −$11,600 to
$86,800); `protection_efficacy` by about $15,000. The decision depends on how much crop frost
really takes, so that is the number to research: how often does it freeze in the bud-break
window, and how much does one frost night cost?

## 8. Make the decision

Install the wind machines: the expected net benefit is positive ($32,000 a year), the chance of a
better year with them is about 76%, and a bad year costs at most the yearly cost of the machines.
The decision would flip if a frost year were much rarer or milder than assumed: with a mean loss
of about 3.4% of the crop instead of 7.3% (`crop_value × loss × 0.775 = $28,000`) protection only
breaks even.

## 9. Compare with the full template

The `winery-frost-yield-risk` template answers the same question with data. Instead of guessing
the frost loss share, it counts the frost nights (daily minimum temperature at or below 0 °C) in
March and April of each season 1996-2025 from a NASA POWER snapshot for the city of Napa, and draws
one of those 30 seasons for each year. It runs 15 years, pays for the machines up front and
reports the net present value (NPV) at 8% a year.

**Desktop.** Press **Templates**, choose the **Wine** category and open **Wine: frost protection
for a vineyard block (NASA POWER frost nights)**. With **Wine** selected, the **Tutorial** link
opens this page. Press **▶ Run** (the template sets seed and trials itself unless you change
**Run settings ▾**).

**Command line.**

```sh run
8ball run --seed 7 templates/winery-frost-yield-risk.8ball.yaml
# => NPV of installing wind machines (15 years, 8%)
# => certainty P(0 ≤ x ≤ +inf) = 92.46%
```

What the template adds, and how it compares:

- **Frost from data.** 16 of the 30 seasons had no frost night, 7 had one, 6 had three and 1999
  had five: one night a season on average. Without protection the block loses about 7.5% of its
  crop in an average year, close to your guess of 7.3%.
- **A yearly benefit like yours.** Its average yearly benefit after maintenance and running,
  about $54,000, less the same machines' installed cost spread over 15 years (about $21,000 a
  year), is about $33,000 a year: your model's $32,000.
- **A higher certainty.** Over 15 years the good and bad years average out, so NPV is positive
  in about 92% of trials, against 76% for a single year. Its NPV is about $289,000.
- **Per-year draws.** Each year draws its own frost season and loss. A tornado chart cannot hold
  such draws at their median, so read the sensitivity printed by `8ball run` instead (frost nights
  explain about 83% of the NPV's variance).

Read the header of the template (the **YAML** tab) for the data source, its limits (a coarse
grid cell that misses the cold air pooling on the valley floor) and the assumptions to replace
with your own block's numbers. The other winery templates are listed in
[Build a model](build-a-model.md#winery-templates). Next: [Tutorial: grow and keep a wine
club](tutorial-wine-club.md) uses the five wine club templates.
