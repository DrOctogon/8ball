# Tutorial: grow and keep a wine club

A winery's club is worth what its members buy over the years, so two numbers drive it: how many
people join and how long they stay. In this tutorial you build a five-year model of a club from
scratch, value the members still in the club after five years, then use the six wine club
templates to choose a club design, retention spend, tiers, a sign-up budget and a loyalty
programme, look at the trade-off between club value and club size, check the bad case and find
out which effect is worth measuring before you spend on it.

Each step shows the desktop app first and then the same step on the command line. The command
blocks are run by the documentation tests, so their output is the output you will see. Plan for
about 50 minutes.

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
software). The model discounts the 60 months at 10% a year (an illustrative rate): a monthly
rate r = 1.1^(1/12) − 1 = 0.797%, month t divided by (1 + r)^t.

**Why the members left at year 5 count.** The club does not close after 60 months. A five-year
NPV counts the $100 paid for every new member but none of what the members still in the club at
month 60 will buy later, so on its own it favours a club that shrinks: sign up fewer, sell
more to those who stay, and stop counting before the loss shows. The model therefore also
computes a **terminal value**: what the month-60 members will still earn (no new sign-ups, no
fixed cost), valued today. A member who earns g = $168.82 / 12 a month and stays each month
with chance s brings, from the next month on, g × s / (1 + r) + g × s² / (1 + r)² + … =
**g × s / (1 + r − s)**: $567.68 for a member past the first year (s = 0.82^(1/12)), $271.54 if
a member kept the first-year churn for ever. The first-year members do not keep it: in each of
the next 12 months, 45 of them (75 × 0.6) finish their first year and gain the difference,
$296.14 each, valued at month 60 with A = 1 / (1 + r) + … + 1 / (1 + r)¹² = 11.40. At the most
likely values the 2,615 tenured and 720 first-year members of month 60 are worth 2,615.4 ×
$567.68 + 719.8 × $271.54 + 45 × 11.40 × $296.14 ≈ $1,832,100 at month 60 ($1,832,102 unrounded), $1,137,591 today
(÷ 1.1⁵). The **club value** is the 5-year NPV plus the terminal value; it is what the rest of
this tutorial compares, with the 5-year NPV shown next to it. The terminal value assumes today's
churn and margin carry on, so it is as uncertain as the tenured churn behind it.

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
  monthly_rate: (1 + 0.10) ^ (1 / 12) - 1
  monthly_margin: margin_per_case / 12
  contribution: members * monthly_margin - joins * acquisition_cost - club_fixed / 12
  npv: NPV(monthly_rate, contribution)
  # What the members left at month 60 will still earn, valued at month 60.
  tenured_value: monthly_margin * stay_tenured / (1 + monthly_rate - stay_tenured)
  first_year_value: monthly_margin * stay_new / (1 + monthly_rate - stay_new)
  annuity_12: (1 - (1 + monthly_rate) ^ (-12)) / monthly_rate
  terminal_flow: IF(PERIOD() = 60, tenured_members * tenured_value + new_members * first_year_value + graduates * annuity_12 * (tenured_value - first_year_value), 0)
  terminal_value: NPV(monthly_rate, terminal_flow)
  club_value: npv + terminal_value
outputs:
  npv:
    label: 5-year NPV of club contribution (10% a year)
    format: currency
  club_value:
    label: Club value, 5-year NPV plus the members left at year 5
    format: currency
  members:
    label: Club members at the end of the month
```

```sh run
8ball validate --strict club-growth.8ball.yaml
# => club-growth.8ball.yaml: ok
```

**Run it.** Desktop: open **Run settings ▾**, enter **Seed** `7` and press **▶ Run**; open
**Results → Distribution** for `npv`, `club_value` and `members`.

```sh run
8ball run --seed 7 club-growth.8ball.yaml
# => 1,549,540.21
# => 2,674,464.36
# => 3,339.53
```

**What it means.** The five years' contribution is worth about **$1.55M** today (P5 about
$1.33M); with the members still in the club after year 5 the club is worth about **$2.67M** (P5
about $2.07M). It ends with about **3,340 members** (90% between about 2,620 and 4,150), a
little more than today's 3,000. The sensitivity list says where that comes from: tenured churn
carries about 56% of the NPV's variance and 69% of the club value's, the join rate about a third
and a quarter. Members who stay past their first year are the value; sign-ups are the size. At
the most likely values (3% join rate, 40% and 18% churn) the model gives an NPV of $1,565,444, a
club value of $2,703,035 and 3,335 members (720 first-year, 2,615 tenured); in the long run the
club would settle near 75 × 0.4 / (1 − 0.95832) + 75 × 0.6 / (1 − 0.98360) ≈ 720 + 2,744 ≈
3,464 members.

## 2. Compare with the growth template

`winery-club-growth-ltv` is the same model with real shipment months (February, May, August,
November) and two timing effects: card declines send 4% of each shipment a month late and summer
heat holds keep 25% of the August shipment until September. It also prices one new member: its
lifetime value after the $100 to sign it up, and the months until it pays that back.

**Desktop.** Press **Templates**, choose the **Wine** category and open **Wine: club growth,
member lifetime value and payback (monthly)**; press **▶ Run**.

```sh run
8ball run --seed 7 templates/winery-club-growth-ltv.8ball.yaml
# => 1,552,346.95
# => 2,686,028.34
# => 328.51
```

The NPV (about $1.55M), the club value (about $2.69M) and the club size (about 3,355 members)
are close to your model's; at the most likely values the delays cost $1,742 of NPV, because
the wine still ships, a month late. A new member is worth about **$329** over its lifetime after
its acquisition cost (P5 about $255), and repays that cost in about **8 months**. Tenured churn
carries 56% of that value's variance and first-year churn 44%: a new member is worth most if it
gets through its first year and then stays.

## 3. Find the best club design

`winery-club-design` lets you change the member discount (10%, 15%, 20%, 25%), the number of
three-bottle shipments a year (2, 4, 6) and whether members may skip or customise a shipment. A
deeper discount earns less a case but signs up and keeps more members; more shipments sell more
wine per member but put off more of them; skipping keeps members but ships less. The template's
header lists the effect sizes.

A decision table simulates every combination of two decisions with the same random numbers.
Start with the five-year NPV alone.

**Desktop.** Open **Wine: club design, discount, shipments and skips (Pareto front)**; then
**Decisions → Decision table · 2D**: **Decision** `club_discount`, **Across**
`shipments_per_year`, **Output** `npv`, **Statistic** `mean`, **Seed** `7`; press **Run table**.

```sh run
8ball decision-table templates/winery-club-design.8ball.yaml --vars club_discount,shipments_per_year --output npv --seed 7
# => best: {"club_discount":0.1,"shipments_per_year":6.0} → 1818708.4052
```

(`skip_allowed` stays at its first value, skips allowed.) On five-year NPV alone the best design
is a 10% discount with six shipments: about **$1.82M**, against about $1.55M for today's design
(15%, four shipments, no skips). Now ask what it does to the club:

```sh run
8ball decision-table templates/winery-club-design.8ball.yaml --vars club_discount,shipments_per_year --output members --seed 7
# => 0.1           4673.4622           3577.0876           1948.4990
```

That design shrinks the club from 3,000 to about **1,950** members: it sells more wine to fewer
people, and the five-year NPV stops counting before the smaller club costs anything. Choose
**Output** `club_value` instead and run the table again:

```sh run
8ball decision-table templates/winery-club-design.8ball.yaml --vars club_discount,shipments_per_year --output club_value --seed 7
# => 0.1        1424505.1209        2795910.3033        2564998.0527
# => best: {"club_discount":0.2,"shipments_per_year":4.0} → 2940519.5369
```

With the members left at year 5 counted, 10% with six shipments is worth about $2.56M, less than
any four-shipment design. The best is a **20% discount with four shipments** (and skips): about
**$2.94M**, with about 4,935 members at year 5. Step 7 weighs value against size.

## 4. Retention spend

`winery-club-retention-spend` adds three ways to keep members: onboarding new members (a welcome
call and tasting, $0-80 once per member; cuts first-year churn), member events ($0-40 a member a
year; cuts all churn) and personal outreach by the club manager ($0-10 a year for each member
past the first year; cuts tenured churn). Each has diminishing returns: the cut is its maximum effect × (1 − e^(−spend /
scale)), and the maximum effect is uncertain.

**Desktop.** Open **Wine: club retention spend on onboarding, events and outreach (VOI)**; then
**Decisions → Optimize** and press **▶ Optimize**.

```sh run
8ball optimize --seed 7 templates/winery-club-retention-spend.8ball.yaml
# => events_spend=10, onboarding_spend=20, outreach_spend=7.5  |  max mean(club_value) 2998600.503685
```

The optimizer maximizes club value. The best of the 125 combinations spends **$20 on onboarding
each new member, $10 a member a year on events and $7.50 a year on outreach to each member past
the first year** (outreach is paid only on them, the members whose churn it cuts). The club value
rises from about $2.69M to about **$3.00M** (about $311,000 more) for about $387,000 of spend
over five years, and the club ends with about 4,080 members instead of 3,355. The five-year NPV
alone falls, by about $56,000 (to about $1.50M): the spend comes now, the members it keeps pay
mostly after year 5. Judged on five-year NPV alone you would spend only $5 a year on outreach
and nothing else. Without the events the club value is about $14,000 lower, and whether the
events pay depends most on how large their effect really is; step 9 asks whether to measure it
before deciding.

## 5. Tiers: offer a downgrade instead of a cancellation

`winery-club-tiers` has three tiers: 3 bottles a shipment (15% off), 6 (20% off) and 12 (25%
off). If downgrades are offered, a share of the 6- and 12-bottle members who would cancel move
one tier down instead, but some members who would have stayed downgrade too.

**Desktop.** Open **Wine: club tiers and offering downgrades instead of cancellations**; then
**Decisions → Decision table · 2D**: **Decision** `offer_downgrades`, **Across** none,
**Output** `club_value`, **Seed** `7`; **Run table**.

```sh run
8ball decision-table templates/winery-club-tiers.8ball.yaml --vars offer_downgrades --output club_value --seed 7
# => 1        3561972.2527
# => 0        3294260.4822
```

Offering downgrades is worth about **$268,000** of club value (3,561,972 − 3,294,260), about
$121,000 of it within the five years, and leaves about 3,349 members at year 5 instead of
3,021. The tier mix moves a little towards the small tier (about 66.7% / 26.5% / 6.7% at year 5
with downgrades, 63.0% / 28.9% / 8.1% without; 60% / 30% / 10% today). Offer the downgrade.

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
# => ads_budget=0, events_budget=1500, referral_budget=1600, tasting_budget=7500  |  max mean(club_value) 3232025.286182
```

Fill the tasting room ($7,500) and the referral programme ($1,600), add $1,500 of events and
spend nothing on ads: club value about **$3.23M** (five-year NPV about $1.89M) with about 4,460
members at year 5. At the most likely values a member from ads brings about $249 of margin over
its whole membership, discounted, a little less than the $250 it costs; a referred member brings
about $577 for $80.

## 7. The trade-off: club value against club size

Club value already counts the members left at year 5, but you may still want a bigger club
than the one worth most (more members to sell a new wine to, a fuller tasting room).
`winery-club-design` has two objectives, mean club value and mean members at year 5, so
`optimize` prints the **Pareto front**: the designs that no other design beats on both.

**Desktop.** With **Wine: club design, discount, shipments and skips (Pareto front)** open, go to
**Decisions → Optimize** and press **▶ Optimize**. The chart shows every design; the highlighted
ones form the **Pareto front (5)**. Click a dot to inspect it.

```sh run
8ball optimize --seed 7 templates/winery-club-design.8ball.yaml
# => Pareto front (5 solutions):
# => club_discount=0.2, shipments_per_year=4, skip_allowed=1  |  max mean(club_value) 2940519.536929, max mean(members) 4934.825810
# => club_discount=0.25, shipments_per_year=4, skip_allowed=1  |  max mean(club_value) 2935030.717755, max mean(members) 5701.392417
```

Read the front from the value end to the size end:

| Design | Mean club value | Mean 5-year NPV | Members at year 5 |
|---|---|---|---|
| 20%, four shipments, skips | $2.94M | $1.36M | 4,935 |
| 25%, four shipments, skips | $2.94M | $1.23M | 5,701 |
| 25%, two shipments, no skips | $1.45M | $0.40M | 6,124 |
| 20%, two shipments, skips | $1.44M | $0.35M | 6,387 |
| 25%, two shipments, skips | $1.38M | $0.22M | 7,338 |

Going from 20% to 25% with four shipments and skips gives up only about $5,500 of club value for
about 766 more members at year 5: almost free. Two shipments a year add members but cost
about half of the club's value. Today's design (15%, four shipments, no skips: $2.69M and 3,355
members) is not on the front: 20% with four shipments and skips beats it on both. The design that
was best on five-year NPV alone (10%, six shipments, skips: $2.56M and 1,948 members) is far
from it.

## 8. The bad case: the 5th percentile

The mean is what you get on average; the 5th percentile (P5) is what you get in one bad case
out of twenty. Compare designs on it with the same decision table.

**Desktop.** In **Decisions → Decision table · 2D** on the design template, choose **Statistic**
`percentile` and **p** `0.05`; **Run table**.

```sh run
8ball decision-table templates/winery-club-design.8ball.yaml --vars club_discount,shipments_per_year --output club_value --stat percentile --p 0.05 --seed 7
# => 0.25         949895.9169        2145519.4820        1967705.2382
# => best: {"club_discount":0.2,"shipments_per_year":4.0} → 2190981.0393
```

The order does not change: 20% with four shipments has the best P5 too (about $2.19M), and 25%
is close (about $2.15M). In a bad case 25% loses a little more: its P5 is about $790,000 below
its mean, against about $750,000 at 20%.

## 9. Which effect to measure first: value of information

The retention effects in step 4 are guesses. Before spending on them, you could measure one, for
example by inviting half of the members to the events for a season and comparing churn (an A/B
test). Value of information says which measurement is worth most: EVPI is what knowing every
assumption before deciding would add to the expected club value, EVPPI what knowing one
assumption would add.

**Desktop.** With **Wine: club retention spend on onboarding, events and outreach (VOI)** open, go
to **Decisions → Value of information**, choose **Output** `club_value` and press **Compute value
of information**.

```sh run
8ball voi templates/winery-club-retention-spend.8ball.yaml --output club_value --seed 7
# => EVPI (perfect information on everything): 60528.941188
# => events_max                    37107.232932       61%
```

Knowing everything would be worth about **$60,500**; knowing the events' maximum effect alone
about **$37,100** (61% of it), outreach's about $13,500 and onboarding's about $8,000. Measure the
events effect first, and spend less than about $37,000 on the test.

## 10. Loyalty points: compare programmes as scenarios

`winery-club-loyalty-points` asks whether to give members points they redeem for wine, and which
kind. Members earn points on what they spend: $306 a year of club wine and, as an illustrative
number, $120 a year in the tasting room. Points are counted in dollars of wine at shelf price,
but a redeemed point costs the winery only the wine's production cost: $95 for every $360 of
points. Some points are never used (breakage, uncertain, about 20%, more if points expire);
the rest are used three months after they are earned. A programme costs $12,000 a year to run
and cuts churn by an uncertain amount, which may differ for first-year and longer-standing
members. The template has four designs, each a named scenario:

- `flat_points`: 5% back in points for everyone;
- `anniversary_bonus`: flat points plus a $30 bottle in points at each membership anniversary,
  meant to get new members through their first year (a further, uncertain cut in first-year
  churn);
- `status_tiers`: Silver members (first year) earn 5% and Gold members (after the first year)
  7.5%, with a further, uncertain cut in tenured churn;
- `expiring_points`: flat points that expire 12 months after they are earned: more points go
  unused, but the cuts in churn are taken as half as large.

The template's base run is **no programme**, so a plain **▶ Run** shows the club without one.
Club value here also subtracts the points earned but not yet used at year 5, valued at what the
wine for them will cost (a cash obligation for planning, not an accounting figure), and it keeps
charging the programme's $12,000 a year after year 5: the club's own fixed cost is the same with
or without a programme, a programme's is not. `gain_vs_no_programme` is a trial's club value less
the same trial's club value without a programme; its **certainty** is the chance that the
programme beats none. `8ball scenarios` runs every design with the same random numbers, so the
differences come from the designs, not from sampling.

**Desktop.** Open **Wine: club loyalty points, four designs against no programme (scenarios,
VOI)**; in **Run settings ▾** enter **Seed** `7`; then **Decisions → Scenarios** and press
**Compare scenarios**.

```sh run
8ball scenarios templates/winery-club-loyalty-points.8ball.yaml --seed 7
# => [4] status_tiers  (5000 trials · seed 7 · latin_hypercube)
# => 2,865,589 (+177,900) *
# => 92.3% (+92.3%) *
```

| Design | Mean club value | P5 club value | Gain over none | Beats none | Members at year 5 | Points owed at year 5 |
|---|---|---|---|---|---|---|
| No programme (base) | $2.69M | $2.06M | | | 3,355 | $0 |
| Flat points | $2.76M | $2.09M | +$67,500 | 71.2% | 3,624 | $3,984 |
| Anniversary bonus | $2.74M | $2.07M | +$47,800 | 62.9% | 3,770 | $9,642 |
| Silver and Gold | $2.87M | $2.19M | +$177,900 | 92.3% | 3,745 | $5,752 |
| Expiring points | $2.63M | $2.00M | −$55,400 | 14.6% | 3,487 | $2,937 |

**What it means.** Silver and Gold is best on average and in a bad case (the 5th percentile),
and beats no programme in 92.3% of trials. The anniversary bonus keeps the most members, but it
gives a bottle a year to every member past the first year while its extra effect is on first-year
churn only, and it owes the most points at year 5. Expiring points give away less wine, but with
half the effect on churn they do not pay for the programme's cost and lose to no programme. If
the programme's cost stopped at year 5, each programme would gain $77,867 more (expiring points
would then gain about $22,400). At the most likely values the gains are smaller (Silver and Gold
+$86,696, flat points +$17,272, the anniversary bonus −$25,259): the template's header checks
these by hand.

The same comparison as a decision: `8ball voi` compares a model's decisions, and a scenario cannot
set a decision, so the template repeats the choice as the decision `choose_programme` (0 none,
1 flat, 2 anniversary, 3 Silver and Gold, 4 expiring). When it is above 0 it wins; at 0, its
value in a plain run and in the scenarios, the scenario's design is used. A decision table over
it gives the scenarios' club values, the mean and the 5th percentile.

**Desktop.** **Decisions → Decision table · 2D**: **Decision** `choose_programme`, **Across**
none, **Output** `club_value`, **Seed** `7`; **Run table**, then again with **Statistic**
`percentile` and **p** `0.05`.

```sh run
8ball decision-table templates/winery-club-loyalty-points.8ball.yaml --vars choose_programme --output club_value --seed 7
# => best: {"choose_programme":3.0} → 2865588.7336
8ball decision-table templates/winery-club-loyalty-points.8ball.yaml --vars choose_programme --output club_value --stat percentile --p 0.05 --seed 7
# => best: {"choose_programme":3.0} → 2185353.2013
```

**Which effect to measure first.** **Decisions → Value of information**, **Output**
`club_value`; **Compute value of information**.

```sh run
8ball voi templates/winery-club-loyalty-points.8ball.yaml --output club_value --seed 7
# => EVPI (perfect information on everything): 5589.057530
# => gold_cut                        592.687202       11%
```

Knowing every effect before choosing would be worth only about **$5,600**, small next to the
gain of about $178,000: the choice hardly depends on them. The one to measure first is Gold's
further cut in tenured churn (about $590, 11%); the basic cut in tenured churn is worth about $45
and the others nothing. Do not pay for a test before launching: launch Silver and Gold and watch
whether Gold members leave less often than members did before.

Loyalty, rebate and free-product promotions for alcohol are regulated by the states, and some
restrict them: check your state's rules before launching; this model does not check legality.

## What to do

For this illustrative club:

1. **Value the club, not just five years of it.** A five-year NPV ignores the members still in
   the club at year 5 and so favours shrinking it; add their terminal value and compare club
   value, with the five-year NPV next to it.
2. **Count first-year and tenured members separately.** Tenured churn carries most of the
   uncertainty in the club's value; a new member is worth most if it gets through its first year.
3. **Move to a 20% discount, four shipments a year and skips allowed**: about $2.94M of club
   value against $2.69M today, and about 4,935 members at year 5. 25% gives about 766 more members
   for about $5,500 less. Do not cut to 10% with six shipments: it earns most within five years
   but leaves about 1,950 members, against 3,000 today.
4. **Spend on keeping members**: about $20 of onboarding per new member, $10 a member a year on
   events and $7.50 a year of outreach to members past their first year. Test the events'
   effect first; do not pay more than about $37,000 for that test.
5. **Offer downgrades** instead of letting 6- and 12-bottle members cancel: about $268,000 of
   club value.
6. **Fill the tasting room and referrals first, then events; no online ads** until a test shows
   ad members cost less or stay longer.
7. **If your state allows it, give Silver and Gold loyalty points**: about $178,000 of club
   value over no programme, better in 92.3% of trials, with about $5,750 of points owed at year
   5. Do not make the points expire. A test before launching is worth little (about $5,600 for
   knowing every effect).

Each template changes one thing against today's club, so the gains above are not simply added
up: a new design changes what retention spend is worth, and the other way round, and loyalty
points and retention spend both cut the same churn. Replace the
illustrative numbers with your own club's data (sign-ups, cancellations by tenure, costs) before
acting on any of these. The other winery templates are listed in
[Build a model](build-a-model.md#winery-templates); the frost-protection tutorial is
[Tutorial: winery](tutorial-winery.md).
