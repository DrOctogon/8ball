# Tutorial: should you buy a multi-tenant commercial building?

A small light-industrial ("flex") building with three tenants is for sale for $5.75M. You would
buy it with a $3.6M loan, hold it five years and sell. In this tutorial you build a small model of
that deal from scratch, run it, read the levered IRR and the debt service coverage ratio (DSCR)
with their percentiles and the chance of a loss, find the assumptions that matter with a tornado
chart, compare a base case with a recession and a rate shock, and make the call. Then you open the
full `re-com-multi-tenant-acquisition` template, which models each tenant's lease, sizes the loan
with the lender's tests, and writes a deal memo as a PDF.

> This model supports one decision under the stated assumptions. It is not investment advice;
> guidance will be added in a future version of 8ball.

Each step shows the desktop app first and then the same step on the command line. The command
blocks are run by the documentation tests, so their output is the output you will see. Plan for
about 25 minutes.

**What you need:** the desktop app, or the `8ball` command built from a source checkout (see
[Getting started](getting-started.md)). Run the commands in a folder that contains the 8ball
`templates/` folder, for example the repository root.

**Conventions.** US dollars; one period per year, year 0 is the purchase and year 5 the sale;
rents are triple net (the tenants pay taxes, insurance and maintenance); rates are decimals a year
(0.0687 = 6.87%); everything is before income tax. Every number is an illustrative assumption;
replace them with the rent roll, a broker's opinion of value and a lender's term sheet.

## 1. Start a blank model

**Desktop.** On the welcome screen press **New blank model** (later: **File → New blank model**,
or **Templates → Start from a blank model**). The **Sheet** tab shows an example with an input
`price`, an assumption `units` and a formula `revenue`. Delete the three rows with the **×** at the
end of each row.

**Command line.** A model is a YAML file; you write it in the steps below and save it as
`flex-building.8ball.yaml`.

## 2. Add the inputs

Inputs are numbers you know or decide:

- `price`: **5750000**, the asking price.
- `rent_now`: **400000**, this year's rent from the three tenants.
- `rent_bump`: **0.03**, the yearly step-up written into the leases.
- `own_costs`: **20000**, the landlord's own yearly costs (management, accounting) that tenants do
  not pay.
- `loan`: **3600000**, about 63% of the price.
- `loan_rate`: **0.0687**, a fixed rate: the 10-year Treasury yield (4.97% in November 2026, FRED
  series GS10) plus a 1.90-point spread; 30-year amortization with monthly payments.

**Desktop.** Under **Inputs** press **+ Input**, type `price` and press Enter; type `5750000` in its
value cell and press Enter. Add the other five the same way.

## 3. Add the assumptions

Assumptions are the numbers you do not know; each one gets a distribution.

- `vacancy_loss`: the share of rent lost to empty space between tenants and to tenants that stop
  paying, on average over the hold. A **triangular** distribution with minimum 0, most likely 0.04
  and maximum 0.15: usually little is lost, but if a big tenant leaves and the space sits empty
  for a year, much more.
- `exit_cap`: the cap rate a buyer will pay in year 5 (price = next year's NOI / cap rate; a higher
  cap rate is a lower price). **Triangular** with minimum 0.065, most likely 0.07 and maximum 0.08.

**Desktop.** Under **Assumptions** press **+ Assumption**, type `vacancy_loss` and press Enter. The
**Define assumption vacancy_loss** panel opens: choose **Triangular**, enter **Minimum** `0`,
**Likeliest** `0.04`, **Maximum** `0.15` and a **Label**; press **Apply**. Add `exit_cap` the same way.

## 4. Add the timeline, the formulas and the outputs

The deal is a series of yearly cash flows, so the model needs a timeline: six periods labelled
0 to 5. Each formula then has one value per year:

- `noi` (net operating income): the rent, stepped up each year, less the vacancy loss and the
  landlord's own costs.
- `debt_service`: twelve monthly payments on the loan (`PMT`); `loan_balance` is what is still
  owed after `year` years (`PV` of the remaining payments).
- `sale`: in year 5, the price a buyer pays (next year's NOI / exit cap rate) less the loan balance.
- `cash_flow`: the equity paid in year 0 (price less loan), then NOI less debt service, plus the sale.
- `levered_irr`: the internal rate of return of those cash flows (`IRR` over the six years).
- `dscr`: NOI / debt service each year; `min_dscr` is the lowest over years 1-5 (`MINIFS`).

**Desktop.** The sheet has no timeline field: open the **YAML** tab and type the model below (or
paste it). Back in the **Sheet** tab, the **◆** at the start of a formula row (**Track as a
forecast**) makes it an output; `levered_irr` and `min_dscr` are already marked.

The certainty range on `levered_irr` (at least 0) gives the chance of not losing money; the one on
`min_dscr` (at least 1.25) the chance that the loan's coverage test holds every year.

```yaml file=flex-building.8ball.yaml
schema: 8ball/v0
name: Flex building acquisition
timeline: { periods: 6, start: 0 }
inputs:
  price: 5750000
  rent_now: 400000
  rent_bump: 0.03
  own_costs: 20000
  loan: 3600000
  loan_rate: 0.0687
assumptions:
  vacancy_loss:
    label: Share of rent lost to empty space and defaults, on average over the hold
    dist: { type: triangular, min: 0.0, mode: 0.04, max: 0.15 }
  exit_cap:
    label: Cap rate at sale (NOI / price)
    dist: { type: triangular, min: 0.065, mode: 0.07, max: 0.08 }
formulas:
  year: PERIOD() - 1
  noi: IF(year = 0, 0, rent_now * (1 + rent_bump) ^ (year - 1) * (1 - vacancy_loss) - own_costs)
  debt_service: IF(year = 0, 0, 12 * PMT(loan_rate / 12, 360, -loan))
  loan_balance: PV(loan_rate / 12, 360 - 12 * year, -12 * PMT(loan_rate / 12, 360, -loan) / 12)
  sale: IF(year = 5, noi * (1 + rent_bump) / exit_cap - loan_balance, 0)
  cash_flow: IF(year = 0, loan - price, noi - debt_service + sale)
  levered_irr: IRR(cash_flow)
  dscr: IF(year = 0, 0, noi / debt_service)
  min_dscr: MINIFS(dscr, year, ">=1")
outputs:
  levered_irr:
    label: Levered IRR
    format: percent
    certainty: { min: 0 }
  min_dscr:
    label: Lowest yearly DSCR
    format: number
    certainty: { min: 1.25 }
```

**Desktop.** Save it with **File → Save as…** as `flex-building.8ball.yaml`.

**Command line.** Save the block above as `flex-building.8ball.yaml` and check it:

```sh run
8ball validate --strict flex-building.8ball.yaml
# => flex-building.8ball.yaml: ok
```

## 5. Run the simulation

A run draws both assumptions 1,000 times (the default number of trials) and works out the five
years for each draw. The seed fixes the random numbers, so the same model and seed give the same
results.

**Desktop.** Open **Run settings ▾** and enter **Seed** `7`, then press **▶ Run**.

**Command line.**

```sh run
8ball run --seed 7 flex-building.8ball.yaml
# => certainty P(0 ≤ x ≤ +inf) = 96.80%
# => certainty P(1.2500 ≤ x ≤ +inf) = 55.30%
```

## 6. Read the results: levered IRR, DSCR and the chance of a loss

**Desktop.** Open **Results → Distribution** and choose `levered_irr`, then `min_dscr`. The big
number next to the **From** field is the **certainty**; below it are the statistics.

- **Levered IRR: mean 6.4%, P5 1.0%, P95 11.0%.** Half the trials earn more than 6.6% (the median),
  one in twenty less than 1.0%. That is about the loan's 6.87% rate: borrowing at 6.87% to buy a
  building whose first-year NOI is about 6.2% of its price (going-in cap rate) adds risk without
  adding return (negative leverage).
- **Chance of a loss: 3.2%** (certainty 96.8% that the IRR is at least 0).
- **Lowest DSCR: mean 1.25, P5 1.17, P95 1.32.** NOI covers the debt service in every trial (the
  minimum is above 1.0), but it stays at or above 1.25, the coverage set here as the loan's
  covenant (illustrative), in only 55.3% of trials: in a bad year the loan would breach it.
- The sensitivity under each output (contribution to variance) puts `vacancy_loss` first for both.

## 7. Find the assumptions that matter: the tornado

A tornado chart moves one assumption at a time from its 10th to its 90th percentile, with the
others at their median, and shows how far the output swings.

**Desktop.** Open **Results → Tornado** and choose the **Output** `levered_irr`.

**Command line.**

```sh run
8ball tornado flex-building.8ball.yaml
# => vacancy_loss                  0.0907        0.0314        0.0593
# => exit_cap                      0.0905        0.0379        0.0526
```

The vacancy loss swings the IRR by about 5.9 points (from 9.1% to 3.1%), the exit cap rate by
5.3 points (9.1% to 3.8%). Both matter about equally: check the tenants' credit and how long
similar space takes to let, and ask a broker for recent sale cap rates.

## 8. Scenarios: base, recession and rate shock

A scenario changes some inputs or assumptions and keeps the rest. `8ball scenarios` runs the base
and each scenario with the same random numbers, so the differences come from the changes, not from
sampling noise.

- **recession**: more empty space and defaults (`vacancy_loss` most likely 0.08, maximum 0.25) and
  a higher cap rate at sale (`exit_cap` most likely 0.0775, maximum 0.09).
- **rate_shock**: the loan's rate is 1.5 points higher (`loan_rate` 0.0837) on the same loan, and
  cap rates rise with it (`exit_cap` most likely 0.0775, maximum 0.0875).

**Desktop.** Open **Decisions → Scenarios**. Type `recession` in **New scenario** and press **Add
scenario**. In the **Assumptions (blank = base parameter)** table enter `0.08` as **mode** and
`0.25` as **max** in the `vacancy_loss` row, and `0.0775` and `0.09` in the `exit_cap` row. Add
`rate_shock` the same way: in the **Inputs (blank = base value)** table enter `0.0837` in the **In
rate_shock** column of `loan_rate`, and set `exit_cap` to `0.0775` and `0.0875`. Press **Compare
scenarios**.

**The model file.** The scenarios are a `scenarios:` section; add it at the end of the file:

```yaml file=flex-building.8ball.yaml
schema: 8ball/v0
name: Flex building acquisition
timeline: { periods: 6, start: 0 }
inputs:
  price: 5750000
  rent_now: 400000
  rent_bump: 0.03
  own_costs: 20000
  loan: 3600000
  loan_rate: 0.0687
assumptions:
  vacancy_loss:
    label: Share of rent lost to empty space and defaults, on average over the hold
    dist: { type: triangular, min: 0.0, mode: 0.04, max: 0.15 }
  exit_cap:
    label: Cap rate at sale (NOI / price)
    dist: { type: triangular, min: 0.065, mode: 0.07, max: 0.08 }
formulas:
  year: PERIOD() - 1
  noi: IF(year = 0, 0, rent_now * (1 + rent_bump) ^ (year - 1) * (1 - vacancy_loss) - own_costs)
  debt_service: IF(year = 0, 0, 12 * PMT(loan_rate / 12, 360, -loan))
  loan_balance: PV(loan_rate / 12, 360 - 12 * year, -12 * PMT(loan_rate / 12, 360, -loan) / 12)
  sale: IF(year = 5, noi * (1 + rent_bump) / exit_cap - loan_balance, 0)
  cash_flow: IF(year = 0, loan - price, noi - debt_service + sale)
  levered_irr: IRR(cash_flow)
  dscr: IF(year = 0, 0, noi / debt_service)
  min_dscr: MINIFS(dscr, year, ">=1")
outputs:
  levered_irr:
    label: Levered IRR
    format: percent
    certainty: { min: 0 }
  min_dscr:
    label: Lowest yearly DSCR
    format: number
    certainty: { min: 1.25 }
scenarios:
  recession:
    description: More empty space and defaults, and a higher cap rate at sale.
    assumptions:
      vacancy_loss: { params: { mode: 0.08, max: 0.25 } }
      exit_cap: { params: { mode: 0.0775, max: 0.09 } }
  rate_shock:
    description: The loan's rate is 1.5 points higher, and cap rates rise with it.
    inputs: { loan_rate: 0.0837 }
    assumptions:
      exit_cap: { params: { mode: 0.0775, max: 0.0875 } }
```

**Command line.**

```sh run
8ball scenarios --seed 7 flex-building.8ball.yaml
# => [2] recession
# => [3] rate_shock
# => 46.3% (-50.5%)
# => 57.9% (-38.9%)
```

| | base | recession | rate shock |
|---|---|---|---|
| Levered IRR, mean | 6.4% | −1.1% | 0.7% |
| Chance of a loss | 3.2% | 53.7% | 42.1% |
| Lowest DSCR, mean | 1.25 | 1.19 | 1.08 |
| DSCR at least 1.25 | 55.3% | 22.3% | 0.0% |

In a recession the deal loses money in about half the trials; with the higher rate it loses in
42% and never meets a 1.25 coverage test. (A lender would lend less at the higher rate; the full
template resizes the loan.)

## 9. Make the decision

Under these assumptions the model does not support buying at $5.75M: the base case returns about
6.4%, no more than the loan costs, the coverage test fails in almost half the trials, and either
downturn makes a loss about as likely as not. What would change the call: a lower price (with the
same loan, mean IRR 9.2% at $5.5M and 12.6% at $5.25M: each $250,000 is 12% of the equity), cheaper
debt, or evidence (signed
renewals, strong tenants) that the vacancy loss will stay near the low end. Try them by changing
the inputs and running again.

## 10. Open the full template

The `re-com-multi-tenant-acquisition` template answers the same question for a larger building
(60,000 sf, five tenants, $12.5M, 7 years) in more detail:

- **Each lease.** Tenant by tenant: contract rent with step-ups to expiry, then a renewal (a yes/no
  draw, 65%) or a new tenant at the market rent of that year after 2-12 months empty, with
  leasing costs (improvements, commissions, free rent) and the landlord's costs on empty space;
  yearly credit loss.
- **The lender's tests.** The loan is the lowest of 65% loan-to-value (LTV), the loan whose debt
  service NOI covers 1.25 times (DSCR) and NOI / 9% (debt yield), at the 10-year Treasury (FRED
  GS10, November 2026) plus a spread. All of them are inputs.
- **Tax depreciation.** Taxable income by year with the building depreciated straight line over 39
  years (nonresidential real property, IRS Publication 946); the IRR stays before tax.
- **Scenarios** `recession` and `rate_shock` (where the loan is resized at the higher rate).

**Desktop.** Press **Templates**, choose the **Real estate** category and open **Real estate:
multi-tenant acquisition (levered IRR, DSCR, scenarios)**. Press **▶ Run**, then **Decisions →
Scenarios → Compare scenarios**.

**Command line.**

```sh run
8ball run --seed 7 templates/re-com-multi-tenant-acquisition.8ball.yaml
# => Levered IRR (equity, before income tax)
# => certainty P(0 ≤ x ≤ +inf) = 99.96%
8ball scenarios --seed 7 templates/re-com-multi-tenant-acquisition.8ball.yaml
# => rate_shock
```

Base: levered IRR mean 6.7% (P5 3.4%), chance of a loss 0.04%, lowest DSCR mean 1.18 (at least 1.0
in 90% of trials; the low years come when the largest tenant leaves). Recession: IRR mean −0.7%, a
loss in 59% of trials. Rate shock: IRR mean 2.5%. Like your model, the template says the deal
depends on the exit cap rate (the largest bar of its tornado) and earns little over the cost of
its debt at this price.

## 11. Write the deal memo

A deal memo is the report of one run: the model's name and description, then for each output the
certainty, VaR and CVaR sentences, a histogram, the statistics, the by-year table and the
sensitivity; then the assumptions and the data sources. The scenario report puts the base and the
two scenarios side by side.

**Desktop.** **File → Export PDF…** writes the report of the open model; **Decisions → Scenarios →
Export PDF…** writes the scenario comparison.

**Command line.**

```sh run
8ball report templates/re-com-multi-tenant-acquisition.8ball.yaml --seed 7 --pdf deal-memo.pdf
# => wrote deal-memo.pdf
8ball scenarios templates/re-com-multi-tenant-acquisition.8ball.yaml --seed 7 --pdf deal-memo-scenarios.pdf
```

The PDF does not carry the template's header comments: state your sources, the assumptions you
changed, and that the memo is not investment advice, when you send it.

## Other commercial real estate templates

| Template | Question |
|---|---|
| `re-com-office-lease-renew-vs-relocate` | A tenant's office lease expires: renew, or move to new space with an allowance and free rent? |
| `re-com-multi-tenant-acquisition` | Buy a five-tenant light-industrial building and hold it 7 years? |
| `re-com-industrial-development` | Build a warehouse, and sell it at stabilisation or hold it? |
| `re-com-refinance-rate-risk` | Will a new loan repay a maturing mortgage, and how much equity might be needed? |
| `re-com-deal-portfolio` | Which of six deals to take under an equity budget and a risk limit? |
