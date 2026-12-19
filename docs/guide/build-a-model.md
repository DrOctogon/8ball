# Build a model

Distributions, price paths, spreadsheet functions, encrypted files and the shipped templates. Field-by-field rules are in the [model reference](../reference/model/README.md).

## Price and rate paths: process assumptions

With a timeline, an assumption can be a path instead of a single draw:

```yaml snippet
timeline: { periods: 12 }
assumptions:
  price: { process: { type: gbm, start: 100, drift: 0.01, volatility: 0.05 } }
outputs:
  price: { risk: {} }        # fan chart, VaR/CVaR and max drawdown of the path
```

Types are `gbm`, `mean_reverting` and `jump_diffusion`; see the [model format](../../specs/tech-architecture/model-format.md#process-assumptions-process) for parameters and formulas. Parameters are **per period**: convert annual figures (drift/12, volatility/√12 for months). Each type is tested against its analytic mean and variance.

To make paths move together, correlate them like any assumptions: `correlations: { pairs: [[oil, freight, 0.6]] }`. The shocks are correlated within each period, not across periods. Pairing a path with a one-draw assumption is refused with an explanation.

## Johnson SU, kernel density and mixtures

Three distributions for shapes the classic gallery does not reach. All three are sampled through their quantile function like every other distribution, so Latin hypercube, Sobol, truncation and correlations work unchanged, and existing models give the same results.

```yaml snippet
data:
  delays: { source: data/delays.csv, time: day, value: minutes }
inputs:
  base_demand: 500
assumptions:
  # Unbounded with adjustable skew and tails: gamma + delta·asinh((x − xi)/lambda) is standard normal
  # (SciPy's johnsonsu(a=gamma, b=delta, loc=xi, scale=lambda)).
  return_pct: { dist: { type: johnson_su, gamma: -0.8, delta: 1.4, xi: 2.2, lambda: 1.4 } }
  # Smooth density through observed values: a data entry's value column (read when the model runs,
  # after its resample) or a list.
  delay: { dist: { type: kde, data: delays, bandwidth: silverman } }
  lead_time: { dist: { type: kde, values: [4, 5, 5, 6, 9, 12], bandwidth: 1.5 } }
  # Weighted blend; weights are normalized and components may use expressions.
  demand:
    dist:
      type: mixture
      components:
        - { weight: 0.85, dist: { type: normal, mean: base_demand, sd: 40 } }
        - { weight: 0.15, dist: { type: lognormal, mean: 900, sd: 300 } }   # promotion weeks
correlations:
  pairs: [[demand, delay, 0.3]]
```

- **Johnson SU** `{gamma, delta, xi, lambda}` (`delta`, `lambda` > 0): closed-form density, cdf, quantile and moments.
- **Kernel density** `{data | values, bandwidth}`: a Gaussian kernel at every value. `bandwidth` is `scott` (default; n^(−1/5) × sample sd) or `silverman` ((3n/4)^(−1/5) × sd), SciPy's factors, or a number: the kernel's standard deviation in the data's units (SciPy's `bw_method` = width / sd with ddof 1). Density and cdf are exact sums over the values; quantiles are found numerically, so each draw evaluates every value: above 5,000 values validation warns (`W013`, or a run warning for a data entry). Mean is the sample mean; variance is the sample variance (divided by n) plus the squared width.
- **Mixture** `{components: [{weight, dist}]}`: weights ≥ 0 with a positive total; components are any distribution except another mixture. Density and cdf are weighted sums (a mixture of continuous and discrete components has a cdf but no density), quantiles invert the mixture cdf (integers for all-discrete mixtures), and moments are exact. Correlating a mixture correlates its quantiles through the copula, as for any other assumption.

All three match SciPy (`scipy.stats.johnsonsu`, `gaussian_kde`, and weighted sums of SciPy distributions) to 1e-10 in density, cdf, quantiles and moments (`oracles/gen_dists_e18.py`).

**Fitting.** `8ball fit`, MCP `fit_distribution` and Python `fit()` consider Johnson SU for continuous data, fitted by maximum likelihood (reaching at least SciPy's likelihood on the fixtures), and list a kernel density (Scott bandwidth over the data) after the ranked fits with `ranked: false`: it is built from the same data, so its goodness of fit is in-sample and it has no AIC or BIC. It is offered for up to 5,000 values.

**Desktop.** The distribution gallery has **Johnson SU** under Continuous and a **Data & mixtures** group: **Kernel density** (values, or a data entry name, and the bandwidth) and **Mixture** (components with a weight, a type and that type's parameters; **Add component**). The preview updates as you type; a kernel density over a data entry is previewed only after the run reads the data.

## Keeping your work safe in the desktop app

- **Unsaved changes are never replaced silently.** New blank model, opening a template, **Open…**, **Import Excel…**, opening a shared model and closing the window ask **Save changes to …?** (**Save**, **Don't save**, **Cancel**) when the model has unsaved changes.
- **Undo and redo.** ⌘Z / ⇧⌘Z (Ctrl+Z / Ctrl+Shift+Z) undo and redo edits the app makes: the Sheet, the distribution editor, the tree, **Use in model**, applying an optimization. After deleting a Sheet row a toast offers **Undo**. The YAML editor keeps its own undo while it has the focus, and text fields undo their own typing.
- **Sheet cells that are not numbers** are marked invalid ("Not a number: the model still uses 500") instead of being dropped. A new assumption is added to the model only when you press **Apply** in its editor.
- **Forecast- and estimate-backed assumptions** open a source panel (forecast or estimate, series, horizon, aggregate, a link to its view) instead of the distribution editor; **Replace with a distribution…** swaps the source explicitly and can be undone.
- **Open, save and export failures** appear under the toolbar with what to do next (**Details** holds the raw text). A file that is not an 8ball model is refused at **Open** with a hint. If the screen itself fails, an error screen keeps your model text (**Copy model text**, **Try again**, **Reload**).
- **Errors in the analysis views** name the cause and the next step; connector failures (timeout, offline, unknown series, missing key) offer **Retry**. A run stopped with Esc or **■ Stop** is marked **Partial results** wherever its numbers show.

## Spreadsheet functions

Since 5.0.0-rc.1 (e28). Formulas use Excel syntax over the model's names. The functions:

| Group | Functions |
|---|---|
| Logic | `IF`, `IFS`, `IFERROR`, `IFNA`, `AND`, `OR`, `NOT`, `XOR`, `TRUE`, `FALSE`, `NA` |
| Math | `ABS`, `SQRT`, `EXP`, `LN`, `LOG`, `LOG10`, `POWER`, `ROUND`, `ROUNDUP`, `ROUNDDOWN`, `INT`, `TRUNC`, `MOD`, `SIGN`, `CEILING`, `FLOOR`, `MROUND`, `PI`, `SIN`, `COS`, `TAN`, `ASIN`, `ACOS`, `ATAN`, `ATAN2`, `SINH`, `COSH`, `TANH` |
| Aggregates | `SUM`, `PRODUCT`, `AVERAGE`, `MIN`, `MAX`, `COUNT`, `MEDIAN`, `SUMPRODUCT`, `STDEV`, `STDEV.S`, `STDEV.P` |
| Conditional aggregates | `SUMIF`, `SUMIFS`, `COUNTIF`, `COUNTIFS`, `AVERAGEIFS`, `MINIFS`, `MAXIFS` |
| Lookup | `INDEX`, `MATCH`, `CHOOSE`, `VLOOKUP`, `HLOOKUP` |
| Dates | `YEAR`, `MONTH`, `DAY`, `DATE`, `EDATE`, `EOMONTH`, `DAYS`, `WEEKDAY`, `NETWORKDAYS` |
| Statistics | `NORMSDIST`, `NORM.S.DIST` |
| Finance | `NPV`, `IRR`, `PMT`, `PV`, `FV`, `NPER` |
| Timeline | `PREV`, `PERIOD` |

**Ranges in aggregates.** `SUM`, `PRODUCT`, `AVERAGE`, `MIN`, `MAX`, `COUNT`, `MEDIAN`, `SUMPRODUCT`, `STDEV`, `STDEV.S`, `STDEV.P`, `IRR`, `NPV` (its values) and `NETWORKDAYS` (its holidays) take a list input or a table input as a range, like Excel's `SUM(A1:B5)`: a table's cells are read row by row, and a table naming other nodes is read per trial. The result is the same, to the bit, as listing the cells one by one; the Excel import writes a range read by an aggregate this way, once, however many formulas read it.

```yaml snippet
inputs:
  q1: 10
  quarters: [[q1, q2, 30, 40]]
formulas:
  q2: q1 * 2
  year: SUM(quarters)              # 100, as SUM(q1, q2, 30, 40)
```

**Conditional aggregates.** `SUMIF(range, criterion, [sum_range])`, `SUMIFS(sum_range, range1, criterion1, …)`, `COUNTIF(range, criterion)`, `COUNTIFS(range1, criterion1, …)`, `AVERAGEIFS(average_range, range1, criterion1, …)`, `MINIFS(min_range, range1, criterion1, …)`, `MAXIFS(max_range, range1, criterion1, …)`.

- A range is a list input, a table input (its cells row by row; also a table naming other nodes) or a per-period value (its row of periods, like `SUM(cash)`). The ranges of one call have the same number of cells (`E024` when known, NaN otherwise); `SUMIF`'s `sum_range` is not resized as Excel does.
- A criterion is a number or expression (equals it), a text `"<op><number>"` with `<op>` one of `=`, `<>`, `<`, `<=`, `>`, `>=` (`">=2027"`, `"<>0"`, `"5"`), or `"<op>" & expression` (`">=" & start_year`), whose value is written with 15 significant digits and read back, as Excel turns a number into text. Text criteria (`"North"`, wildcards) are `E024`: formulas are numeric; the Excel import folds them ([importing an Excel model](excel.md#importing-an-excel-model)).
- Numbers compare as LibreOffice compares them: equal within a relative 2⁻⁴⁸, so `0.1 + 0.2` equals `0.3`; `<`, `>` exclude, `<=`, `>=` include equal values. A missing value (NaN: an error, a blank or text cell of an imported range) equals nothing, so only `<>` selects it; a NaN criterion gives NaN; a selected NaN value gives NaN.
- Nothing selected: `SUMIFS` and `COUNTIFS` give 0, `MINIFS`/`MAXIFS` 0 (as Excel), `AVERAGEIFS` NaN (Excel's #DIV/0!).

```yaml snippet
timeline: { periods: 5, start: 2027 }
inputs:
  regions: [1, 2, 1, 3]
  sales: [120, 80, 95, 60]
formulas:
  year: 2026 + PERIOD()
  cash: 100 * PERIOD()
  late_cash: SUMIFS(cash, year, ">=2029")    # 1,200
  region_1: SUMIF(regions, 1, sales)          # 215
  big: COUNTIF(sales, ">" & 90)               # 2
```

**MATCH and INDEX.** `MATCH(key, range, [type])` searches a list or a one-row or one-column table: type `0` finds the first value equal to the key, `1` (the default) the last value ≤ the key on a range sorted ascending, `-1` the last value ≥ the key on a range sorted descending (binary search, as Excel; a constant range must be sorted, else `E024`). It returns the 1-based position, or NaN (#N/A). `INDEX(table, row, column)` returns a cell of a table (row and column truncated), `INDEX(list, k)` or `INDEX(one-line table, k)` the k-th value; an index outside the range, or `INDEX(table, k)` on a 2-D table, gives NaN (`E024` when known). Keys, indexes and table cells (tables naming nodes) may vary per trial:

```yaml snippet
inputs:
  years: [[2026, 2027, 2028]]
  regions: [10, 20, 30]
  price: [[1.5, 2.5, 3.5], [4, 5, 6], [7, 8, 9]]
formulas:
  p: INDEX(price, MATCH(region, regions, 0), MATCH(year, years, 0))
```

**Dates** are Excel serial numbers in the 1900 date system: serial 1 is 1900-01-01, serial 60 is 1900-02-29 (Excel keeps Lotus 1-2-3's leap year 1900), from 61 (1900-03-01) a serial counts real days from 1899-12-30, and serial 0 is "1900-01-00"; the last date is 9999-12-31 (2958465). Fractions (times of day) are dropped; a serial below 0 or past the last date gives NaN (#NUM!). `YEAR`, `MONTH`, `DAY` take a serial apart; `DATE(year, month, day)` builds one (years 0–1899 mean 1900–3799, months and days carry over: `DATE(2020, 13, 0)` is 2020-12-31; a year outside 0–9999 is NaN); `EDATE(start, months)` is the same day `months` later, at most the month's last day (2020-01-31 + 1 month = 2020-02-29); `EOMONTH(start, months)` that month's last day; `DAYS(end, start)` is `end − start`; `WEEKDAY(serial, [type])` numbers the days as Excel (type 1 Sunday = 1 … Saturday = 7, 2 Monday = 1, 3 Monday = 0, 11–17 the week starting Monday … Sunday); `NETWORKDAYS(start, end, [holidays])` counts Monday–Friday days from start to end inclusive, less the holidays (a list, each counted once), negative when end is before start. Before 1900-03-01 the values are Excel's; LibreOffice, which has no 1900-02-29, differs there.

`NA()` is a missing value (Excel's #N/A); `IFNA(value, fallback)` gives `fallback` when `value` is missing. 8ball has one missing value (NaN) for #N/A, `0/0` and invalid arguments (Excel's #NUM!), so `IFNA` also catches those; a division of a non-zero number by zero is ±infinity (Excel's #DIV/0!), which `IFNA` passes on and `IFERROR` catches.

**Text.** A formula may produce text: a literal `"North"`, `&` and `CONCATENATE`, `IF`/`IFS`/`CHOOSE`/`IFERROR`/`IFNA` whose branches are all text, `LEFT(text, [n])`, `RIGHT(text, [n])`, `MID(text, start, n)`, `UPPER`, `LOWER`, `TRIM` (spaces only) and `TEXT(number, format)` with a constant format `0`, `0.0…`, `#,##0`, `#,##0.0…`, `0%`, `0.0…%`, `General` or `@` (others are `E023`; rounding half away from zero, as Excel). `LEN` and `VALUE` (plain numbers, a sign, decimals, an exponent, a trailing `%`) turn text into numbers, and `=`/`<>` compare text ignoring case. A number used as text is written as Excel's General format does (15 significant digits) for 0.001 ≤ |x| < 10¹⁵; other numbers, `MID` with a start below 1 and `VALUE` of other text give an error in that trial. A text input (`region: North`) is text. Each value is text or a number in every trial: mixing them is `E028`. A text output has no numeric statistics; its result lists each value with its count and share (`text.categories` in `--json`; `result["band"].categories` in Python, `eb_run(...)$text` in R; a Categories table in the desktop Results view and in the HTML, PDF and workbook reports), and trials with an error are `invalid_trials`.

```yaml
schema: 8ball/v0
name: Text example
inputs: { region: North }
assumptions:
  demand: { dist: { type: uniform, min: 0, max: 1 } }
formulas:
  band: IF(demand < 0.25, "low", IF(demand < 0.75, "mid", "high"))
  label: UPPER(LEFT(region, 3)) & "-" & band
outputs:
  label: {}
```

## Encrypted model and data files

```sh norun needs a passphrase from the keychain or a terminal prompt
8ball credentials set passphrase               # or: export EIGHTBALL_PASSPHRASE=...
8ball encrypt model.8ball.yaml                 # writes model.8ball.yaml.age
8ball encrypt data/sales.csv                   # writes data/sales.csv.age
8ball run model.8ball.yaml.age                 # the model can reference data/sales.csv.age
8ball decrypt model.8ball.yaml.age --out plain.8ball.yaml
```

Files use the [age](https://age-encryption.org) format with a passphrase (scrypt) recipient, so the standard `age`/`rage` tools can also open them. `encrypt` and `decrypt` refuse to overwrite an existing output without `--force`, and leave the input in place (delete the plaintext yourself). The passphrase comes from a passphrase given for the session (Python `passphrase=`, the desktop dialog), then `EIGHTBALL_PASSPHRASE`, then the OS keychain entry, then a terminal prompt (CLI only; the MCP server never prompts). A wrong passphrase fails with "wrong passphrase" and writes nothing.

Data files are decrypted into memory and parsed from there: CSV/TSV, JSON, Excel/ODS and Parquet. SQLite can only be read from a file on disk, so an encrypted SQLite database is refused rather than written out as plaintext; decrypt it yourself first. Commands that write a model back (`fmt`, `optimize --apply`, Python `Model.save`, desktop Save) encrypt it again when the path ends in `.age`. Model history stores plaintext model text, so it is refused for `.age` models (`run --record` warns and skips it).

**What this protects:** the contents of model and data files at rest (a copied disk, backup or shared folder). **What it does not protect:** the decrypted model and data in memory while 8ball runs; file names, sizes and timestamps; and everything 8ball writes in plaintext unless you encrypt it — run outputs (`run --out` receipts, results and trials), HTML reports, forecast CSVs, fetched data, and anything an AI provider receives. Anyone with the passphrase (or the keychain entry, or the environment variable) can read the files. Each open derives the key with scrypt, which takes about a second by design.

## Large models

**Large models** (e29, measured on a 10-core M4 laptop, release build). A model of 100,000 formulas
(`python3 oracles/gen_large_model.py 100000 > large.8ball.yaml`: 100 chains of 1,000 formulas over 10
normal assumptions) runs 10,000 trials in about 7 s with a 143 MB peak (`8ball run large.8ball.yaml
--json`; 0.5 s of it loading and compiling); before e29 it took 8.9 s and 4.06 GB, because a block
of 4,096 trials kept every node's values until the block ended. Single-period models without
iterated cycles now drop a node's values after its last reader; multi-period models and models
with iterated cycles keep them. Excel import: the Ofgem workbooks of half a million formula cells
import and check their values in about 20 s (Annex 2 and 3), the 1.7-million-cell Supplementary
workbook in a few minutes with several GB of memory (see the e15 spike, "After e29").

## Templates

New templates: `reorder-point`, `sq-policy`, `spare-parts`, `segment-pricing`, `seat-protection` and `competitive-pricing`. Finance templates: `european-option` (GBM price paths checked against Black–Scholes for every expiry month), `portfolio-var` (ten-day VaR, CVaR and drawdown of three correlated assets) and `cvar-allocation` (maximize return with a CVaR floor; analytic optimum 63.5% risky). Forecasting template: `promo-price-demand` (six months of units ordered when the list price rises; monthly units follow price with persistent shocks, so it uses `regression_arima` with an AR(1) error order and a rolling-window backtest, and shifts the forecast by the fitted price coefficient for the planned price; synthetic data from `scripts/gen_promo_price_demand.py`; see [forecast](forecast.md#worked-example-price-driven-demand)).

### Beauty & cosmetics templates

Eight templates model decisions of a beauty brand (skincare, makeup, fragrance, body care). Each header states the business question, the mechanics and which numbers are illustrative industry-typical assumptions (all of them, except the fetched data in `beauty-ingredient-cost-risk`).

| Template | Question | Features |
|---|---|---|
| `beauty-product-launch` | Is a new face-serum launch worth it over 24 months, and when does it break even? | monthly timeline with `PREV`, ACV build, trial and repeat, correlated trial/repeat/ACV, NPV with certainty and VaR/CVaR, fan chart of cumulative contribution |
| `beauty-shade-range-inventory` | How many units per shade group of a 36-shade foundation to produce? | Dirichlet shade mix from gamma draws, MOQ as decision minima, expiry write-offs and retailer returns, CMA-ES over 5 integer decisions with a worst-group fill-rate requirement |
| `beauty-holiday-gift-sets` | How many Q4 fragrance gift sets to build, and in which box? | newsvendor with returns, liquidation and chargebacks; integer × categorical grid search; sell-through chance requirement; checked against the critical-ratio answer |
| `beauty-trade-promotion-roi` | How deep and how long should a mascara price promotion be? | weekly timeline, pantry loading with `PREV`, cannibalization, forward buying, retailer funding; incremental profit and ROI with VaR/CVaR; grid over depth × duration with a CVaR floor (`decision-table … --stat cvar`) |
| `beauty-trade-promotion-roi-estimated` | The same, with the price elasticity estimated from three years of weekly scan data | `estimates:` (log-log elasticity with promotion, month seasonality and holidays) and a `from_estimate` assumption on synthetic sales (`scripts/gen_beauty_sales.py`) |
| `beauty-product-launch-estimated` | The serum launch, with promotion lift and the post-promotion dip measured on an analogue serum | `estimates:` (lift against a trend + seasonality baseline, two dip weeks) and `from_estimate` with `dist: t` |
| `beauty-influencer-marketing-mix` | How to split $2M across creators, retail media, search and sampling? | saturating response curves, correlated channel effectiveness (Gaussian copula), CMA-ES over budget shares with a sum constraint and a CVaR floor, efficient frontier (`8ball frontier`) |
| `beauty-ingredient-cost-risk` | How much gross margin is at risk from fragrance-material prices and the euro, and what should be hedged? | fetched BLS PPI and ECB EUR/USD forecast 12 months, correlated with an illustrative cost driver; VaR/CVaR; 5 × 5 hedge grid under a CVaR floor |

```sh run
8ball run templates/beauty-product-launch.8ball.yaml
8ball optimize templates/beauty-holiday-gift-sets.8ball.yaml
8ball decision-table templates/beauty-trade-promotion-roi.8ball.yaml --vars promo_depth,promo_weeks --output incremental_profit --stat cvar
8ball frontier templates/beauty-influencer-marketing-mix.8ball.yaml --points 8
```

### Nail-industry templates

Templates for nail polish and gel brands and nail salons, listed under Beauty & cosmetics in the desktop gallery. Each header states the business question, the seed-7 results and where every number comes from: a cited public source (URL and year) or an illustrative assumption; synthetic data say so in the file name.

| Template | Question | Features |
|---|---|---|
| `nail-gel-polish-launch` | Launch a gel polish line nationally now, test-market it first, or stop? | `decision_tree` with simulated payoffs per market, LED/UV kit attach rate, listing fees, certainty-equivalent rollback and break-even probabilities |
| `nail-salon-unit-economics` | What does an 8-chair salon make a month, commission or booth rent, and what should a gel manicure cost? | service mix with prices, durations and product cost; chair capacity; break-even utilisation; text output (`better_staffing`); technician pay checked against BLS OEWS 39-5092; grid optimization of the gel price |
| `nail-press-on-dtc-subscription` | Is $60k a month of paid acquisition for a press-on nail subscription worth it, and what is a customer worth against CAC? | monthly timeline with `PREV`, subscriber stock and churn, sizing-fit returns, correlated conversion and churn, cohort value with `PERIOD()`, LTV/CAC certainty, payback months |
| `nail-shade-seasonality-inventory` | How many core and limited-edition trend shade bottles to order for spring? | forecast from synthetic weekly sales (`resample` to monthly means, seasonal methods, holdout), `from_forecast` with `aggregate: mean`, carry-over and markdowns, CMA-ES over two orders with a fill-rate chance requirement |
| `nail-salon-expansion-scenarios` | Open a second salon, and how much do a slow ramp, a technician shortage or franchising change the answer? | 60-month timeline with ramp-up and per-month staffing draws, payback months, named `scenarios:` run with common random numbers (`8ball scenarios`) |
| `nail-reformulation-compliance` | When to switch a gel polish to a reformulated version before an ingredient restriction applies, and is accelerated testing worth it? | the EU TPO restriction (Commission Regulation (EU) 2025/877) as the cited case; monthly timeline with development and stability time, old-stock write-off, supply gap and lasting delisting with `PREV`; grid over switch month × testing plan |

```sh run
8ball tree templates/nail-gel-polish-launch.8ball.yaml
8ball optimize templates/nail-salon-unit-economics.8ball.yaml
8ball scenarios templates/nail-salon-expansion-scenarios.8ball.yaml --trials 1000
```

### Winery templates

Templates for a small-to-mid US winery (5,000-50,000 cases a year, an estate vineyard and contracted grapes), listed under Wine in the desktop gallery. Each header states the business question, the seed-7 results and where every number comes from: a primary source the author opened (URL and access date) or an illustrative assumption. Step by step: [Tutorial: should a winery pay for frost protection?](tutorial-winery.md).

| Template | Question | Features |
|---|---|---|
| `winery-frost-yield-risk` | Do wind machines pay for a 40-acre Napa Valley block? | frost nights in March-April counted from a NASA POWER daily minimum temperature snapshot (Napa, 1996-2025) as an empirical distribution drawn per year; 15-year timeline, NPV with certainty and VaR/CVaR, payback years |
| `winery-barrel-aging-cash` | How much cash do three vintages of a reserve red tie up, and when should each be released? | 96-month timeline with three vintages, inventory at cost with `PREV`, peak cash tied up; grid over the release age (24-42 months) |
| `winery-club-vs-three-tier` | What share of 20,000 cases should go direct through the wine club rather than three-tier distribution? | wine club churn and rising acquisition cost against distributor and retailer margins; federal excise with the TTB still-wine rate and CBMA credits as inputs; grid over the direct share, risk with `decision-table --stat percentile` |
| `winery-vineyard-buy-vs-contract` | Buy and farm a vineyard or keep contracting the grapes over 10 years? | 10-year timeline with grape-price trend and shocks, per-year yields, land appreciation; NPV of buying minus contracting; named `scenarios:` (grape glut, shortage, flat land) with common random numbers |
| `winery-packaging-cost-lock` | Lock the glass bottle price for 12 months or buy at market? | fetched BLS PPI for glass container manufacturing (PCU327213327213) forecast 12 months, correlated with other packaging inflation; budget variance with VaR/CVaR; grid over the locked share under a CVaR floor |

```sh run
8ball optimize templates/winery-club-vs-three-tier.8ball.yaml
8ball scenarios templates/winery-vineyard-buy-vs-contract.8ball.yaml --trials 1000
```

### Wine club templates

Five-year monthly models of the wine club of the same US winery (20,000 cases a year, a $30 wine, a tasting room and 3,000 club members), listed under Wine in the desktop gallery. The decision metric is club value: the 5-year NPV of club contribution (at an illustrative 10% a year) plus the terminal value of the members still in the club at year 5 (their later margin, g × s / (1 + r − s) a member, discounted to today), so that a design that shrinks the club is not rewarded for stopping the count at year 5; the 5-year NPV and the number of members at year 5 are shown next to it. Every behavioural number (join rate, churn, the effects of discounts, retention spend, downgrades and loyalty points, points breakage, costs per member by source) is an illustrative assumption; each header checks its headline numbers by hand. Step by step: [Tutorial: grow and keep a wine club](tutorial-wine-club.md).

| Template | Question | Features |
|---|---|---|
| `winery-club-growth-ltv` | How big will the club be in five years, and what is one new member worth? | 60-month timeline; first-year and tenured members as two `PREV` pools (higher churn in the first 12 months); shipment months with card declines and summer heat holds shipping a month late; terminal value of the members left at year 5 (club value); member lifetime value and payback months |
| `winery-club-design` | Which discount, number of shipments a year and skip policy? | 24 designs trading margin against sign-ups, churn and cases per member; two objectives (club value, members at year 5) give a Pareto front; risk with `decision-table --stat percentile` |
| `winery-club-retention-spend` | How much to spend per member on onboarding, events and outreach? | churn cuts with diminishing returns (exponential saturation) and uncertain maximum effects; grid optimization; value of information (`8ball voi`) on which effect to measure first |
| `winery-club-tiers` | Offer 6- and 12-bottle members a smaller tier instead of letting them cancel? | three tiers with their own discount and churn; downgrades from would-be cancellations and from members who would have stayed; value of offering downgrades and the tier mix |
| `winery-club-acquisition-mix` | How to split the sign-up budget across the tasting room, events, online ads and referrals? | cost per member, monthly capacity and churn by source; budget constraint; grid optimization |
| `winery-club-loyalty-points` | Give members loyalty points redeemed for wine, and which design: flat, anniversary bonus, Silver and Gold, or expiring points? | points redeemed at production cost after a 3-month lag, uncertain breakage and churn cuts by tenure; anniversary bonus at month 12 of tenure in the two-pool model; points owed at year 5 subtracted from club value; named `scenarios:` with common random numbers and the chance of beating no programme; the same choice as a decision for `decision-table` and `8ball voi` |

```sh run
8ball optimize templates/winery-club-design.8ball.yaml
8ball voi templates/winery-club-retention-spend.8ball.yaml --output club_value
8ball scenarios templates/winery-club-loyalty-points.8ball.yaml --trials 1000
```

### Functional beverage templates

Templates for US functional drink brands (kombucha, electrolyte drinks, adaptogen sparkling drinks). Each header states the business question, the seed-7 results and where every number comes from: a cited public source (URL and access date) or an illustrative assumption. The models make no health or efficacy claims: functional ingredients appear only as costs and product attributes. A step-by-step walk-through is in the [functional beverage tutorial](tutorial-beverage.md).

| Template | Question | Features |
|---|---|---|
| `beverage-retail-launch` | Take a national grocery listing now, launch in one region first, or not launch? | `decision_tree` with simulated two-year profits per market, slotting fees per store, velocity (units per store per week) and delisting below a hurdle at a 26-week review, Bayes update from the regional read, certainty-equivalent rollback |
| `beverage-copacker-vs-own-line` | Keep paying a co-packer per can, or buy an own canning line, over five years? | yearly timeline with `PERIOD()`, co-packer MOQ surplus per flavour, own-line capex, resale, fixed cost, capacity and uptime with overflow to the co-packer, NPV saving with `certainty` and CVaR; break-even volume checked by hand in the header |
| `beverage-kombucha-shelf-life` | What best-by date should a raw kombucha carry, given unsold-at-date write-offs, cold-chain excursions and lots that reach 0.5% ABV? | the TTB 0.5% ABV threshold (ttb.gov/kombucha) as the cited rule; weekly timeline with `per_period` draws per lot (`yes_no` excursion, crossing draw), withdrawn-lot cost, grid over the code with a chance requirement on withdrawn lots |
| `beverage-ingredient-cost-risk` | How much gross profit is at risk from aluminium can, sugar and functional-ingredient prices, and how much to lock in? | fetched BLS PPI WPU103103 (aluminum cans and can components) and WPU0253 (refined sugar products) forecast 12 months; illustrative functional-ingredient inflation; VaR/CVaR; 5 × 5 grid of can contract and sugar forward shares under a CVaR floor |
| `beverage-dtc-subscription` | Is $40k a month of paid acquisition for a monthly drink case subscription worth it, and what is a customer worth against CAC? | monthly timeline with `PREV`, subscriber stock and churn, uncertain shipping per case and transit damage, correlated conversion and churn, cohort value with `PERIOD()`, LTV/CAC certainty, payback months |

```sh run
8ball tree templates/beverage-retail-launch.8ball.yaml
8ball optimize templates/beverage-kombucha-shelf-life.8ball.yaml
```

### Real estate templates

US real estate decision models, listed under Real estate in the desktop gallery (with `futura-apartments`). Each header states the question, units and conventions, the seed-7 results and where every number comes from: a FRED series fetched into `templates/data` (series ID, URL and access date) or an illustrative assumption. US tax depreciation (27.5-year straight line for residential rental property) and lending terms are editable inputs. These models support one decision under the stated assumptions; they are not investment advice, and guidance will be added in a future version of 8ball. Step by step: [real estate tutorials](tutorial-real-estate.md).

<!-- Real estate templates, residential (e41). -->
| Template | Question | Features |
|---|---|---|
| `re-res-single-family-rental` | Buy a $350,000 house with 25% down and rent it out for 10 years? | yearly timeline, mortgage rate around the latest Freddie Mac PMMS (FRED MORTGAGE30US), appreciation drawn per year from FHFA HPI yearly changes (USSTHPI), vacancy from the Census rental vacancy rate (RRVRUSQ156N); after-tax IRR with 27.5-year depreciation and recapture, cash on cash, NPV, chance of loss; recession and rate-shock `scenarios:` with common random numbers |
| `re-res-small-multifamily-value-add` | Renovate an 8-unit building, then sell at stabilisation or refinance and hold to year 10? | renovation overrun and rent uplift, per-year vacancy, cap rate at refinance and exit, refinance sized by loan-to-value and debt service coverage; IRR of each path and the NPV of holding minus selling |
| `re-res-fix-and-flip` | What is the most to offer for a house needing a $60,000 rehab? | rehab overrun correlated with holding months, hard-money interest and points, sale-price risk; `decision-table` over the offer price for mean profit and chance of loss |
| `re-res-build-to-rent` | Does a 20-townhome build-to-rent project earn enough over its cost? | construction cost escalation drawn from yearly changes of the BLS PPI for residential construction inputs (WPUIP2311001, via FRED), construction and lease-up time, cap rate; development profit, yield on cost and the spread over the cap rate |
| `re-res-rent-vs-buy` | Should a household buy a $400,000 home or rent and invest the difference? | yearly timeline, mortgage at the latest PMMS rate, FHFA appreciation per year, investment returns per year; wealth difference after 10 years, chance buying is ahead, break-even year |

```sh run
8ball scenarios templates/re-res-single-family-rental.8ball.yaml --trials 1000
8ball decision-table templates/re-res-fix-and-flip.8ball.yaml --vars offer_price --output loss --points 7
```
<!-- End of real estate templates, residential. -->

### Commercial real estate templates

Templates for US commercial property: a tenant's lease decision, a leveraged multi-tenant acquisition, a warehouse development, a refinancing under interest-rate risk and the choice among several deals. Each header states the business question, units and conventions, the seed-7 results and where every number comes from: a primary public source the author opened (FRED series with URL and access date, IRS Publication 946 for the 39-year depreciation) or an illustrative assumption (cap rates, market rents and construction costs are illustrative). Lending terms (LTV, DSCR, debt yield) and the depreciation period are inputs. The models support one decision under the stated assumptions; they are not investment advice, and guidance will be added in a future version of 8ball. Step by step: [Tutorial: should you buy a multi-tenant commercial building?](tutorial-real-estate-commercial.md).

| Template | Question | Features |
|---|---|---|
| `re-com-office-lease-renew-vs-relocate` | A tenant's office lease expires: renew at the landlord's offer, or move to new space with an improvement allowance and free rent? | 10-year timeline, `NPV` of occupancy cost for each option, build-out overage over the allowance, moving, overlap rent and lost work days; saving with `certainty` and CVaR |
| `re-com-multi-tenant-acquisition` | Buy a five-tenant light-industrial building with a fixed-rate loan and hold it 7 years? | rent roll with lease rollover, `yes_no` renewals, downtime, leasing costs, per-year credit loss, exit cap rate; loan sized by the lowest of LTV, DSCR and debt yield (`PMT`, `PV`); levered `IRR`, lowest DSCR (`MINIFS`), taxable income with 39-year straight-line depreciation; `scenarios:` base, recession, rate shock |
| `re-com-industrial-development` | Build a 120,000 sf warehouse, and sell it at stabilisation or hold it 5 years? | hard-cost escalation forecast from the fetched PPI for new warehouse building construction (FRED PCU236221236221), overrun, construction loan interest over construction and lease-up time, profit on cost and the development yield spread; sell-or-hold decision with `decision-table` and `optimize` |
| `re-com-refinance-rate-risk` | Will a new loan repay a $17.5M mortgage maturing in 24 months, and how much equity might be needed? | 10-year Treasury at maturity forecast from the fetched FRED GS10 series, cap and lender spreads, new loan sized by LTV, DSCR and debt yield (text output names the binding test); chance of a shortfall, equity needed with upper-tail VaR/CVaR |
| `re-com-deal-portfolio` | Which of six deals to take with $18M of equity and a CVaR 95% floor of −$4.8M? | six 0/1 decisions with a shared market factor and deal-specific risk; `optimize` checks all 64 combinations (grid) under a budget constraint and a CVaR requirement |

```sh run
8ball scenarios templates/re-com-multi-tenant-acquisition.8ball.yaml --trials 1000
8ball optimize templates/re-com-deal-portfolio.8ball.yaml
```

### Decision analysis templates

One template per decision method, with winery and beverage examples; tutorials and an overview are in [Decision analysis](decision-analysis.md). Every number is an illustrative assumption, and each header checks the headline numbers by hand.

| Template | Question | Features |
|---|---|---|
| `da-market-test-value` | Should a beverage brand pay for a market test before a national launch? | `decision_tree` with Bayes-updated probabilities after the test's read, EVPI, value of the test's imperfect information and its break-even cost |
| `da-grape-contract-risk-attitude` | Fixed grape contract, spot market or half of each? | `decision_tree` rolled back with a certainty equivalent (exponential utility); the choice flips with risk tolerance at R ≈ 102 and R ≈ 301 |
| `da-kombucha-pilot-options` | Launch a kombucha nationally now, or pilot one region and decide at months 6 and 12? | staged `decision_tree` with two Bayes-updated reads; value of the option to learn and stop against committing now |
| `da-winery-capital-portfolio` | Which of four winery capital projects to fund within a budget? | 0/1 decisions, correlated normal present values (Gaussian copula), budget constraint, CVaR floor; optimizer pick against ranking by mean NPV |
| `da-sensitivity-and-scenarios` | What shelf price and how many cases for a new rosé, and when does it lose money? | tornado, two-way decision table, scenario discovery, named scenarios with common random numbers, report |

## Fit a distribution to data

When past observations of an uncertain quantity exist, let the data choose the distribution. `8ball fit DATA --column COL`, MCP `fit_distribution` and Python `fit()` rank candidate families by Anderson–Darling (or Kolmogorov–Smirnov, AIC, BIC) and list a kernel density last.

In the desktop app, **Results → Fit to data** does the same: enter the data file (**Browse…**) and, if it is not the first numeric column, the column; pick the ranking and press **Fit distributions**. The table lists each fit with its scores (lower fits better); choose an assumption under **Use for assumption**, choose a fit under **Use** and press **Use in model** to make that fit the assumption's distribution. The `?` next to the button explains the scores.

## Expert judgement to a distribution

With no data, ask an expert. `8ball elicit --low 800 --likely 1200 --high 2000` turns a low, most likely and high value (read as the 10th, 50th and 90th percentiles, with optional `--min` and `--max`) into a metalog distribution; `8ball elicit "about 1,200 a month, rarely above 2,000"` reads a judgement in words through a local or configured LLM first (as `8ball ask`; no LLM is used for the numbers).

In the desktop app, open the **✦ Assistant** drawer: **Expert judgement to a distribution** takes either **Low · likely · high** (no LLM needed) or **In words** (the drawer's LLM; when none is connected it says how to connect one). **Make distribution** shows the metalog with its P5, P50 and P95; choose an assumption and press **Use** to put it in the model.
