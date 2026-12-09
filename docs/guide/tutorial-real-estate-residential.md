# Tutorial: should you buy a house to rent out?

An investor can buy a $350,000 house with 25% down and a 30-year mortgage and rent it out for
$2,400 a month. Over ten years the rent pays most of the costs, and the sale at the end returns
the down payment plus whatever the house gained. In this tutorial you build a small model of
that deal from scratch, run it, read the internal rate of return (IRR), the net present value
(NPV) and the chance of losing money, find the assumption that matters with a tornado chart,
compare a recession and a rate shock, make the decision, and then open the full
`re-res-single-family-rental` template and write a deal memo.

> This model supports one decision under the stated assumptions. It is not investment advice;
> guidance will be added in a future version of 8ball.

Each step shows the desktop app first and then the same step on the command line. The command
blocks are run by the documentation tests, so their output is the output you will see. Plan for
about 25 minutes.

**What you need:** the desktop app, or the `8ball` command built from a source checkout (see
[Getting started](getting-started.md)). Run the commands in a folder that contains the 8ball
`templates/` folder, for example the repository root.

**Units and conventions:** US dollars, not adjusted for inflation; rates are decimals a year
(0.0796 = 7.96%); one period is one year, from year 0 (the purchase) to year 10 (the sale). The
model is before income tax; the full template adds depreciation and taxes.

## 1. Start a blank model

**Desktop.** On the welcome screen press **New blank model** (later: **File → New blank model**,
or **Templates → Start from a blank model**). The **Sheet** tab shows an example with an input
`price`, an assumption `units` and a formula `revenue`. Delete the three rows with the **×** at the
end of each row.

**Command line.** A model is a YAML file; you write it in the steps below and save it as
`rental-house.8ball.yaml`.

## 2. Add the inputs

Inputs are numbers you know or decide:

- `price` **350000**, `down_payment` **87500** (25%) and `closing_costs` **10500** (3%).
- `mortgage_rate` **0.0796**: the Freddie Mac 30-year fixed rate was 7.21% in the week of
  2026-12-03 (FRED series MORTGAGE30US, https://fred.stlouisfed.org/series/MORTGAGE30US, read on
  2026-12-08), plus about 0.75 points that lenders typically charge for an investment property
  (an illustrative assumption).
- `monthly_rent` **2400** in year 1.
- `operating_cost_share` **0.40**: management, repairs, property tax and insurance as a share of
  the rent collected (illustrative).
- `selling_cost_rate` **0.06** (commission and closing costs at the sale) and `discount_rate`
  **0.08**, the return you ask of your own money (both illustrative).

**Desktop.** Under **Inputs** press **+ Input**, type `price` and press Enter; type `350000` in its
value cell and press Enter. Add the other seven the same way.

## 3. Add the assumptions

Assumptions are the numbers you do not know; each one gets a distribution. All three are
**Triangular** (minimum, most likely, maximum):

- `vacancy`: the share of the year's rent lost to empty months and unpaid rent. The US rental
  vacancy rate (U.S. Census Bureau, FRED series RRVRUSQ156N,
  https://fred.stlouisfed.org/series/RRVRUSQ156N, read on 2026-12-08) was 7.6% in 2026 Q3, its
  lowest in the last ten years was 5.6% and its record 11.1%: **0.056**, **0.076**, **0.111**.
- `rent_growth`: the yearly rent increase, **0.01**, **0.03**, **0.05** (illustrative).
- `appreciation`: the average yearly change of the house's value over the ten years. In the
  FHFA US house price index (FRED series USSTHPI, https://fred.stlouisfed.org/series/USSTHPI,
  read on 2026-12-08) the ten-year averages since 1975, third quarter to third quarter, ranged
  from 0.1% a year (2006-2016) to 7.8% (1975-1985), with a median of 4.4%: **0.001**, **0.044**,
  **0.078**.

**Desktop.** Under **Assumptions** press **+ Assumption**, type `vacancy` and press Enter. The
**Define assumption vacancy** panel opens: choose **Triangular**, enter **Minimum** `0.056`,
**Likeliest** `0.076`, **Maximum** `0.111` and the **Label** "Vacancy and credit loss"; press
**Apply**. Add `rent_growth` and `appreciation` the same way.

## 4. Add the yearly timeline, the formulas and the outputs

The model runs year by year: a **timeline** of 11 periods, year 0 to year 10. `PERIOD()` is 1 in
the first period, so `year` is `PERIOD() - 1`. Each year's cash flow is the rent less the costs
and the mortgage payment; year 0 is the cash you put in, and year 10 adds the sale less the loan
still owed. From that row of cash flows `IRR` gives the internal rate of return, `NPV` the value
today at your 8% (Excel's `NPV` discounts the first value by one year, so the result is multiplied
by 1.08 to put year 0 today), and `SUM` the cash returned less the cash put in.

```text
payment   = 12 × PMT(rate / 12, 360, −loan)                 the yearly mortgage payment
rent      = 12 × monthly rent × (1 + rent growth)^(year − 1) × (1 − vacancy)
noi       = rent × (1 − operating cost share)                net operating income
value     = price × (1 + appreciation)^year
balance   = −FV(rate / 12, 12 × year, −payment / 12, loan)    the loan still owed
cash flow = noi − payment, plus in year 10 the sale: value × (1 − selling costs) − balance
```

**Desktop.** The timeline and these per-year formulas are quickest to type in the model file:
open the **YAML** tab and make it read like the block below (the inputs and assumptions are the
ones you added; add `timeline`, `formulas`, `outputs` and, for step 8, `scenarios`). The
**Sheet** tab then lists every formula, and each output has the **◆** (**Track as a forecast**)
set.

```yaml file=rental-house.8ball.yaml
schema: 8ball/v0
name: Rental house
timeline: { periods: 11, start: 0 }
inputs:
  price: 350000
  down_payment: 87500
  closing_costs: 10500
  mortgage_rate: 0.0796
  monthly_rent: 2400
  operating_cost_share: 0.40
  selling_cost_rate: 0.06
  discount_rate: 0.08
assumptions:
  vacancy:
    label: Vacancy and credit loss
    dist: { type: triangular, min: 0.056, mode: 0.076, max: 0.111 }
  rent_growth:
    label: Rent growth per year
    dist: { type: triangular, min: 0.01, mode: 0.03, max: 0.05 }
  appreciation:
    label: Average house value change per year over 10 years
    dist: { type: triangular, min: 0.001, mode: 0.044, max: 0.078 }
formulas:
  year: PERIOD() - 1
  loan: price - down_payment
  payment: 12 * PMT(mortgage_rate / 12, 360, -loan)
  rent: IF(year = 0, 0, 12 * monthly_rent * (1 + rent_growth) ^ (year - 1) * (1 - vacancy))
  noi: rent * (1 - operating_cost_share)
  value: price * (1 + appreciation) ^ year
  balance: -FV(mortgage_rate / 12, 12 * year, -payment / 12, loan)
  cash_flow: IF(year = 0, -(down_payment + closing_costs), noi - payment + IF(year = 10, value * (1 - selling_cost_rate) - balance, 0))
  irr: IRR(cash_flow)
  npv: NPV(discount_rate, cash_flow) * (1 + discount_rate)
  profit: SUM(cash_flow)
outputs:
  irr:
    label: IRR on the cash put in, 10 years
    format: percent
  npv:
    label: NPV at 8% a year
    format: currency
    certainty: { min: 0 }
  profit:
    label: Cash returned less cash put in
    format: currency
    certainty: { max: 0 }
  cash_flow:
    label: Cash flow by year
    format: currency
scenarios:
  recession:
    description: House prices flat for a decade, higher vacancy.
    assumptions:
      appreciation:
        dist: { type: triangular, min: -0.03, mode: 0.0, max: 0.02 }
      vacancy:
        dist: { type: triangular, min: 0.076, mode: 0.095, max: 0.111 }
  rate_shock:
    description: The mortgage rate 2 points higher.
    inputs:
      mortgage_rate: 0.0996
```

**Desktop.** Save it with **File → Save as…** as `rental-house.8ball.yaml`.

**Command line.** Save the block above as `rental-house.8ball.yaml` and check it:

```sh run
8ball validate --strict rental-house.8ball.yaml
# => rental-house.8ball.yaml: ok
```

## 5. Run the simulation

A run draws the three assumptions 1,000 times (the default number of trials) and computes the
ten years for each draw. The seed fixes the random numbers, so the same model and seed give the
same results.

**Desktop.** Open **Run settings ▾** and enter **Seed** `7`, then press **▶ Run**.

**Command line.**

```sh run
8ball run --seed 7 rental-house.8ball.yaml
# => irr — IRR on the cash put in, 10 years
# => certainty P(0 ≤ x ≤ +inf) = 38.80%
# => certainty P(-inf ≤ x ≤ 0) = 4.80%
```

## 6. Read the results

**Desktop.** Open **Results → Distribution** and pick an output from the tabs at the top.

- **irr**: mean **6.7%**, **P5** 0.2%, **P95** 12.3%. Half the trials earn more than 7.1% a year
  on the $98,000 put in, one in twenty less than 0.2%.
- **npv**: the **From** field holds `0` and the certainty is **38.80%**: in 39% of trials the deal
  earns more than the 8% you ask; the mean NPV is about **−$8,200**. The IRR and the NPV say the
  same thing: on average the house earns a little less than 8%.
- **profit**: the **to** field holds `0`, so the certainty is the **chance of loss**, **4.80%**:
  in about one trial in 21 you get back less cash than you put in.
- **cash_flow**: the **By period** table shows the years: about −$7,100 in year 1 (the mortgage
  payment of about $23,000 is more than the net operating income of about $16,000), shrinking as
  the rent grows, then about +$267,000 in year 10 with the sale. This deal is a bet on the
  house's value, not on its rent.

## 7. Find the assumption that matters: the tornado

A tornado chart moves one assumption at a time from its 10th to its 90th percentile, with the
others at their median, and shows how far each output swings.

**Desktop.** Open **Results → Tornado** and choose the **Output** `irr`.

**Command line.**

```sh run
8ball tornado rental-house.8ball.yaml
# => appreciation                  0.0164        0.1111        0.0946
```

Appreciation moves the IRR from 1.6% to 11.1%; rent growth by about 1 point and vacancy by less
than half a point. Before buying, research the local house market more than the rent.

## 8. Compare a recession and a rate shock

The model's `scenarios` section keeps two variants in the same file: a **recession** (house
prices flat for a decade, as in 2006-2016, with higher vacancy) and a **rate shock** (you lock a
mortgage 2 points higher; the 30-year rate rose from 3.22% to 7.08% in 2022). `8ball scenarios`
runs the base and both scenarios with the same seed and the same random numbers (common random
numbers), so the differences come from the scenarios, not from chance.

**Desktop.** Open **Decisions → Scenarios**: the list shows `recession` and `rate_shock` with
their overrides. Press **Compare scenarios**.

**Command line.**

```sh run
8ball scenarios --seed 7 rental-house.8ball.yaml
# => Rental house · 3 runs with common random numbers: seed 7, 1000 trials each
# => certainty                            38.8%           0.0% (-38.8%) *          13.9% (-24.9%) *
```

| | base | recession | rate shock |
|---|---|---|---|
| mean IRR | 6.7% | −7.0% | 3.4% |
| chance NPV ≥ 0 | 39% | 0% | 14% |
| chance of loss | 4.8% | 96% | 21% |

In a decade like 2006-2016 this house almost surely loses money; two more points on the
mortgage halve the IRR.

## 9. Make the decision

Under these assumptions, do not buy at $350,000: the expected IRR (6.7%) is below the 8% you ask
of your money, the NPV is positive in only 39% of trials, and the deal depends on house prices
rising. It would come close at a lower price: at the same rent with 25% down, each $10,000 off
the price adds about a third of a point of IRR and about $3,400 of NPV; at $330,000 (down
payment $82,500) the mean NPV is about −$1,500 and positive in 46.5% of trials. Try it: change
`price` and `down_payment`, run again and read the certainty of `npv`.

## 10. Open the full template and write a deal memo

The `re-res-single-family-rental` template is this deal with more detail: property tax and
insurance growing with inflation, management and repairs as shares of rent, an investor rate
premium over the latest MORTGAGE30US value, US federal income tax with 27.5-year straight-line
depreciation of the building and the tax on the sale (depreciation recapture and capital gains),
vacancy drawn each year and the house value drawn year by year from 30 years of the FHFA index.
The data snapshots ship in `templates/data` with their source, URL and fetch date.

**Desktop.** Press **Templates**, choose the **Real estate** category and open **Real estate:
single-family rental (IRR, scenarios, FRED data)**. With **Real estate** selected, the
**Tutorial** link opens the real estate tutorials page. Press **▶ Run**.

**Command line.**

```sh run
8ball run --seed 7 templates/re-res-single-family-rental.8ball.yaml
# => irr — After-tax IRR on equity, 10-year hold
# => certainty P(-inf ≤ x ≤ 0) = 3.32%
```

The template's after-tax IRR is about 7.2% (depreciation saves tax every year, the sale pays
part of it back), its chance of loss 3.3% and its NPV at 8% positive in 43% of trials: the same
answer as your model.

**The deal memo.** A PDF report of the run is the memo to file with the decision: the model's
question, each output's distribution with its certainty and percentiles, the by-year table, the
tornado of contribution to variance, the assumptions and the data sources.

**Desktop.** **File → Export PDF…**; for the scenarios, **Decisions → Scenarios → Export PDF…**.

**Command line.**

```sh run
8ball report templates/re-res-single-family-rental.8ball.yaml --seed 7 --pdf deal-memo.pdf
# => wrote deal-memo.pdf
8ball scenarios templates/re-res-single-family-rental.8ball.yaml --seed 7 --pdf deal-memo-scenarios.pdf
# => wrote deal-memo-scenarios.pdf
```

Read the header of the template (the **YAML** tab) for every assumption, what is cited and what
is illustrative, and replace the numbers with your listing, a rent survey, a lender quote and
your own tax situation. The other residential templates are listed in
[Build a model](build-a-model.md#real-estate-templates).
