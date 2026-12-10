# Tutorial: grow and keep a wine club

A winery's club is worth what its members buy over the years, so two numbers drive it: how many
people join and how long they stay. In this tutorial you build a five-year model of a club from
scratch, then use the five wine club templates to choose a club design, retention spend, tiers
and a sign-up budget, look at the trade-off between club value and club size, check the bad
case and find out which effect is worth measuring before you spend on it.

Each step shows the desktop app first and then the same step on the command line. The command
blocks are run by the documentation tests, so their output is the output you will see. Plan for
about 40 minutes.

**What you need:** the desktop app, or the `8ball` command built from a source checkout (see
[Getting started](getting-started.md)). Run the commands in a folder that contains the 8ball
`templates/` folder, for example the repository root.

The winery is the one in `winery-club-vs-three-tier`: 20,000 cases a year of a $30 wine, a
tasting room and a club of 3,000 members, each taking four shipments of three bottles (one case)
a year. Every behavioural number (join rate, churn, the effect of a discount, an event or a
phone call) is an illustrative assumption, not a benchmark: replace it with your own club's
numbers.

## 1. Build the growth model

One club case earns the club price (the $360 case price less the 15% member discount) less 3%
card fees, $25 of shipping the winery pays, $8 of compliance and $95 of production cost:
360 × 0.85 × 0.97 − 25 − 8 − 95 = **$168.82**.

Members join from the tasting room (2,500 visitors a month × a join rate) and leave at a churn
rate that is higher in their first 12 months than later. The model keeps two pools:

- `new_members`, in their first year: each month a share `stay_new = (1 − first-year churn)^(1/12)`
  of them stays, and this month's joiners come in;
- `tenured_members`, past their first year: each month `stay_tenured = (1 − tenured churn)^(1/12)`
  stays, and the joiners of 12 months ago who are still members (`joins × stay_new^12`) come in
  from the first pool. This is exact because the same number joins every month.

Each month the club earns its members × $168.82 / 12, less $100 for every new member (staff
commission, the waived tasting fee and a welcome gift) and a fixed $5,000 (club manager,
software). The model discounts the 60 months at 10% a year (an illustrative rate).

**Desktop.** On the welcome screen press **New blank model**, open the **YAML** tab and replace the
text with the model below; then **File → Save as…** `club-growth.8ball.yaml`.

**Command line.** Save the block below as `club-growth.8ball.yaml` and check it:

```yaml file=club-growth.8ball.yaml
schema: 8ball/v0
name: Club growth
timeline: { periods: 60, start: 1 }
inputs:
  starting_members: 3000
  visitors_per_month: 2500
  margin_per_case: 168.82
  acquisition_cost: 100
  club_fixed: 60000
assumptions:
  join_rate:
    label: Share of tasting-room visitors who join the club
    dist: { type: triangular, min: 0.02, mode: 0.03, max: 0.045 }
  first_year_churn:
    label: Share of new members who leave within their first 12 months
    dist: { type: triangular, min: 0.30, mode: 0.40, max: 0.55 }
  tenured_churn:
    label: Share of members past their first year who leave each year
    dist: { type: triangular, min: 0.12, mode: 0.18, max: 0.26 }
formulas:
  joins: visitors_per_month * join_rate
  stay_new: (1 - first_year_churn) ^ (1 / 12)
  stay_tenured: (1 - tenured_churn) ^ (1 / 12)
  graduates: IF(PERIOD() > 12, joins * stay_new ^ 12, 0)
  new_members: PREV(new_members, 0) * stay_new + joins - graduates
  tenured_members: PREV(tenured_members, starting_members) * stay_tenured + graduates
  members: new_members + tenured_members
  contribution: members * margin_per_case / 12 - joins * acquisition_cost - club_fixed / 12
  npv: NPV((1 + 0.10) ^ (1 / 12) - 1, contribution)
outputs:
  npv:
    label: 5-year NPV of club contribution (10% a year)
    format: currency
  members:
    label: Club members at the end of the month
```

```sh run
8ball validate --strict club-growth.8ball.yaml
# => club-growth.8ball.yaml: ok
```

**Run it.** Desktop: open **Run settings ▾**, enter **Seed** `7` and press **▶ Run**; open
**Results → Distribution** for `npv` and `members`.

```sh run
8ball run --seed 7 club-growth.8ball.yaml
# => 1,549,540.21
# => 3,339.53
```

**What it means.** Over five years the club is worth about **$1.55M** today (P5 about $1.33M);
it ends with about **3,340 members** (90% between about 2,620 and 4,150), a little more than
today's 3,000. The sensitivity list says where that comes from: tenured churn carries about 56%
of the NPV's variance and the join rate about a third. Members who stay past their first year are the
value; sign-ups are the size. At the most likely values (3% join rate, 40% and 18% churn) the
model gives $1,565,444 and 3,335 members; in the long run the club would settle near
75 × 0.4 / (1 − 0.95832) + 75 × 0.6 / (1 − 0.98360) ≈ 720 + 2,744 ≈ 3,464 members.

## 2. Compare with the growth template

`winery-club-growth-ltv` is the same model with real shipment months (February, May, August,
November) and two timing effects: card declines send 4% of each shipment a month late and summer
heat holds keep 25% of the August shipment until September. It also prices one new member: its
5-year value after the $100 to sign it up, and the months until it pays that back.

**Desktop.** Press **Templates**, choose the **Wine** category and open **Wine: club growth,
member lifetime value and payback (monthly)**; press **▶ Run**.

```sh run
8ball run --seed 7 templates/winery-club-growth-ltv.8ball.yaml
# => 1,552,346.95
# => 236.36
```

The NPV (about $1.55M) and the club size (about 3,355 members) are close to your model's; at
the most likely values the delays cost $1,742 of NPV, because the wine still ships, a month late. A new member is worth
about **$236** over five years after its acquisition cost, and repays that cost in about **8
months**. Since first-year churn carries most of that value's variance, the first year is where
to work on keeping members.

## 3. Find the best club design

`winery-club-design` lets you change the member discount (10%, 15%, 20%, 25%), the number of
three-bottle shipments a year (2, 4, 6) and whether members may skip or customise a shipment. A
deeper discount earns less a case but signs up and keeps more members; more shipments sell more
wine per member but put off more of them; skipping keeps members but ships less. The template's
header lists the effect sizes.

A decision table simulates every combination of two decisions with the same random numbers.

**Desktop.** Open **Wine: club design, discount, shipments and skips (Pareto front)**; then
**Decisions → Decision table · 2D**: **Decision** `club_discount`, **Across**
`shipments_per_year`, **Output** `npv`, **Statistic** `mean`, **Seed** `7`; press **Run table**.

```sh run
8ball decision-table templates/winery-club-design.8ball.yaml --vars club_discount,shipments_per_year --output npv --seed 7
# => best: {"club_discount":0.1,"shipments_per_year":6.0} → 1818708.4052
```

(`skip_allowed` stays at its first value, skips allowed.) For five-year NPV alone, the best
design is a 10% discount with six shipments: about **$1.82M**, against about $1.55M for today's
design (15%, four shipments, no skips). Now ask what it does to the club:

```sh run
8ball decision-table templates/winery-club-design.8ball.yaml --vars club_discount,shipments_per_year --output members --seed 7
# => 0.1           4673.4622           3577.0876           1948.4990
```

That design shrinks the club from 3,000 to about **1,950** members: it sells more wine to fewer
people. Step 6 weighs value against size.

## 4. Retention spend

`winery-club-retention-spend` adds three ways to keep members: onboarding new members (a welcome
call and tasting, $0-80 once per member; cuts first-year churn), member events ($0-40 a member a
year; cuts all churn) and personal outreach by the club manager ($0-10 a member a year; cuts
tenured churn). Each has diminishing returns: the cut is its maximum effect × (1 − e^(−spend /
scale)), and the maximum effect is uncertain.

**Desktop.** Open **Wine: club retention spend on onboarding, events and outreach (VOI)**; then
**Decisions → Optimize** and press **▶ Optimize**.

```sh run
8ball optimize --seed 7 templates/winery-club-retention-spend.8ball.yaml
# => events_spend=0, onboarding_spend=0, outreach_spend=2.5  |  max mean(npv) 1575130.174008
```

The best of the 125 combinations is light outreach: **$2.50 a member a year**, no onboarding and
no events. NPV rises from about $1.554M to about **$1.575M** (about $21,000 more) and the club
ends with about 3,500 members instead of 3,355. $5 gives about the same, and at $10 the
outreach costs more than the members it keeps; onboarding and events do not pay back within five
years at these effects. Step 9 asks whether to measure the effects before deciding.

## 5. Tiers: offer a downgrade instead of a cancellation

`winery-club-tiers` has three tiers: 3 bottles a shipment (15% off), 6 (20% off) and 12 (25%
off). If downgrades are offered, a share of the 6- and 12-bottle members who would cancel move
one tier down instead, but some members who would have stayed downgrade too.

**Desktop.** Open **Wine: club tiers and offering downgrades instead of cancellations**; then
**Decisions → Decision table · 2D**: **Decision** `offer_downgrades`, **Across** none,
**Output** `npv`, **Seed** `7`; **Run table**.

```sh run
8ball decision-table templates/winery-club-tiers.8ball.yaml --vars offer_downgrades --output npv --seed 7
# => 1        2365439.8733
# => 0        2244249.4272
```

Offering downgrades is worth about **$121,000** over five years (2,365,440 − 2,244,249) and
leaves about 3,349 members at year 5 instead of 3,021. The tier mix moves a little towards the
small tier (about 66.7% / 26.6% / 6.7% at year 5 with downgrades, 63.0% / 28.9% / 8.1%
without; 60% / 30% / 10% today). Offer the downgrade.

## 6. Acquisition mix

`winery-club-acquisition-mix` spends up to $12,000 a month on sign-ups through four sources,
each with a cost per member, a monthly limit and its own churn: the tasting room ($100, up to
about 75 a month, 25% churn), events ($150, 30, uncertain churn around 30%), member referrals
($80, 20, 18% churn) and online ads (uncertain cost around $250, 100, uncertain churn around
45%).

**Desktop.** Open **Wine: club sign-up budget across tasting room, events, ads and referrals**;
then **Decisions → Optimize** and press **▶ Optimize**; **Apply to model** sets the budgets.

```sh run
8ball optimize --seed 7 templates/winery-club-acquisition-mix.8ball.yaml
# => ads_budget=0, events_budget=1500, referral_budget=1600, tasting_budget=7500  |  max mean(npv) 1886186.535742
```

Fill the tasting room ($7,500) and the referral programme ($1,600), add $1,500 of events and
spend nothing on ads: NPV about **$1.89M** with about 4,460 members at year 5. A member from ads
brings about $241 of margin over five years at the most likely values, less than the $250 it
costs; a referred member brings about $444 for $80.

## 7. The trade-off: club value against club size

Step 3 showed that the design with the best NPV shrinks the club. `winery-club-design` has two
objectives, mean NPV and mean members at year 5, so `optimize` prints the **Pareto front**: the
designs that no other design beats on both.

**Desktop.** With **Wine: club design, discount, shipments and skips (Pareto front)** open, go to
**Decisions → Optimize** and press **▶ Optimize**. The chart shows every design; the highlighted
ones form the **Pareto front (13)**. Click a dot to inspect it.

```sh run
8ball optimize --seed 7 templates/winery-club-design.8ball.yaml
# => Pareto front (13 solutions):
# => club_discount=0.1, shipments_per_year=6, skip_allowed=1  |  max mean(npv) 1818708.405200, max mean(members) 1948.499004
# => club_discount=0.1, shipments_per_year=4, skip_allowed=1  |  max mean(npv) 1528071.112715, max mean(members) 3577.087617
# => club_discount=0.15, shipments_per_year=4, skip_allowed=1  |  max mean(npv) 1461491.050867, max mean(members) 4227.757706
```

Read the front from the value end to the size end:

| Design | Mean NPV | Members at year 5 |
|---|---|---|
| 10%, six shipments, skips | $1.82M | 1,948 |
| 10%, four shipments, skips | $1.53M | 3,577 |
| 15%, four shipments, skips | $1.46M | 4,228 |
| 25%, two shipments, skips | $0.22M | 7,338 |

Going from the first design to 15% with four shipments and skips gives up about $357,000 of NPV
for about 2,279 more members at year 5, about **$157 a member**. A five-year NPV gives no credit
for the members still in the club at year 5; if you expect each of them to earn more than about
$157 (in today's money) after year 5, the bigger club is the better choice. Today's design (15%,
four shipments, no skips: $1.55M and 3,355 members) is not on the front: 25% with six shipments
and skips ($1.61M and 3,435 members) beats it on both.

## 8. The bad case: the 5th percentile

The mean is what you get on average; the 5th percentile (P5) is what you get in a bad year out
of twenty. Compare designs on it with the same decision table.

**Desktop.** In **Decisions → Decision table · 2D** on the design template, choose **Statistic**
`percentile` and **p** `0.05`; **Run table**.

```sh run
8ball decision-table templates/winery-club-design.8ball.yaml --vars club_discount,shipments_per_year --output npv --stat percentile --p 0.05 --seed 7
# => 0.1         403830.9912        1269896.8017        1441588.9904
# => best: {"club_discount":0.1,"shipments_per_year":6.0} → 1441588.9904
```

The order does not change: 10% with six shipments has the best P5 too (about $1.44M). But it is
the riskier of the two value designs: its P5 is about $377,000 below its mean, against about
$258,000 for 10% with four shipments. Six shipments lean more on members liking that much wine.

## 9. Which effect to measure first: value of information

The retention effects in step 4 are guesses. Before spending on them, you could measure one, for
example by giving half of next season's new members the outreach and comparing churn (an A/B
test). Value of information says which measurement is worth most: EVPI is what knowing every
assumption before deciding would add to the expected NPV, EVPPI what knowing one assumption would
add.

**Desktop.** With **Wine: club retention spend on onboarding, events and outreach (VOI)** open, go
to **Decisions → Value of information**, choose **Output** `npv` and press **Compute value of
information**.

```sh run
8ball voi templates/winery-club-retention-spend.8ball.yaml --output npv --seed 7
# => EVPI (perfect information on everything): 11927.736797
# => outreach_max                   7637.079789       64%
```

Knowing everything would be worth about **$11,900**; knowing outreach's maximum effect alone
about **$7,600** (64% of it), onboarding's about $2,400 and events' about $1,200. Measure the
outreach effect first, and spend less than about $7,600 on the test.

## What to do

For this illustrative club:

1. **Count first-year and tenured members separately.** Tenured churn carries most of the
   club's value; first-year churn most of a new member's value.
2. **Choose the design on the value-size front, not on NPV alone.** The design with the best
   five-year NPV (10%, six shipments) shrinks the club by about a third; 15% with four shipments and
   skips costs about $157 of NPV per extra member kept at year 5. Allow skips.
3. **Spend a little on outreach** ($2.50 a member a year), and test its effect on new members
   before spending more; do not pay more than about $7,600 for that test.
4. **Offer downgrades** instead of letting 6- and 12-bottle members cancel: about $121,000 over
   five years.
5. **Fill the tasting room and referrals first, then events; no online ads** until a test shows
   ad members cost less or stay longer.

Replace the illustrative numbers with your own club's data (sign-ups, cancellations by tenure,
costs) before acting on any of these. The other winery templates are listed in
[Build a model](build-a-model.md#winery-templates); the frost-protection tutorial is
[Tutorial: winery](tutorial-winery.md).
