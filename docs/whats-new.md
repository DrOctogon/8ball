# What's new

User-visible changes per release, in plain language. The full list, with developer detail, is in [CHANGELOG.md](../CHANGELOG.md). All releases so far are unsigned testing prereleases.

## 7.0.0-rc.3

- **Wine club templates and a tutorial.** Six ready-made five-year models of a winery's wine club: how big the club gets and what one new member is worth (with higher churn in a member's first year, card declines and summer heat holds), the club design (discount, shipments a year, skipping) with the trade-off between club value and club size, how much to spend on keeping members, offering a smaller tier instead of a cancellation, where to spend the sign-up budget, and whether to give members loyalty points redeemed for wine (flat points, an anniversary bonus, Silver and Gold status or expiring points, compared side by side with the same random numbers, with the points still owed at year 5). Choices are compared on club value: five years of club contribution plus what the members still in the club after five years will bring. In the desktop gallery under Wine, with a step-by-step [tutorial](guide/tutorial-wine-club.md) that also shows the 5th-percentile risk view and which effect to measure first. Every behavioural number is an illustrative assumption. See [wine club templates](guide/build-a-model.md#wine-club-templates).
- **Value-add real estate template.** `re-res-small-multifamily-value-add` now prices its sales on the next year's net operating income, the usual convention. Its results changed (selling in year 2 now returns 9.7% instead of 6.1%; holding still comes out ahead).
- **Decision tables check the statistic.** A percentile needs a fraction such as 0.05 for the 5th percentile; `--p 5` used to give the largest value without warning and now stops with an error. A missing threshold for a probability is also an error.


## 7.0.0-rc.2

- **Decision analysis templates.** Five worked examples of decision methods for a winery and a beverage brand: whether a market test is worth its cost (decision tree and value of information), a grape contract against the spot market (risk attitude), a kombucha pilot with expand-or-stop decisions (staged decisions), choosing capital projects under a budget (portfolio) and sensitivity and scenarios for a rosé launch. In the desktop gallery under Decision analysis, with an [overview](guide/decision-analysis.md) and a 15-20 minute step-by-step tutorial for each: [decision trees](guide/tutorial-da-decision-trees.md), [risk attitude](guide/tutorial-da-risk-attitude.md), [staged decisions](guide/tutorial-da-staged-decisions.md), [portfolio](guide/tutorial-da-portfolio.md) and [sensitivity and scenarios](guide/tutorial-da-scenarios.md).
- **Winery templates and a tutorial.** Five ready-made models for a small-to-mid US winery: whether frost protection pays (frost nights from NASA weather data for Napa), the cash tied up by barrel aging and when to release, wine club against three-tier distribution (with federal excise and small-producer credits), buying a vineyard against contracting grapes, and locking the price of glass bottles. In the desktop gallery under the new Wine category, with a link to a step-by-step [tutorial](guide/tutorial-winery.md) that builds a frost-protection model from scratch. See [winery templates](guide/build-a-model.md#winery-templates).
- **Functional beverage templates.** Five ready-made models for US kombucha, electrolyte and adaptogen drink brands: a retail launch decision tree with slotting fees and a delisting review, co-packer or own canning line, kombucha shelf life and the 0.5% ABV threshold, can and sugar cost risk from BLS price indexes, and a direct-to-consumer case subscription. See [functional beverage templates](guide/build-a-model.md#functional-beverage-templates).
- **Residential real estate templates and a tutorial.** Five ready-made US models: buying a single-family rental (after-tax IRR with depreciation, chance of loss, recession and rate-shock scenarios), a small multifamily value-add (sell or refinance and hold), a fix and flip (the maximum offer), a build-to-rent development, and rent vs buy for a household. Mortgage rates, house prices, rental vacancy and construction input prices come from public FRED series shipped with the templates. In the desktop gallery under the new Real estate category, with a step-by-step [tutorial](guide/tutorial-real-estate-residential.md) that ends with a PDF deal memo. The models support one decision under stated assumptions; they are not investment advice. See [real estate templates](guide/build-a-model.md#real-estate-templates).
- **Commercial real estate templates and a tutorial.** Five ready-made models for US commercial property: renewing an office lease or relocating, buying a multi-tenant building with a loan (levered IRR, DSCR, a recession and a rate shock), developing a warehouse and selling or holding it (construction cost escalation from the government's producer price index), refinancing a maturing loan when rates may rise (10-year Treasury from FRED), and choosing among several deals under an equity budget and a risk limit. In the desktop gallery under Real estate, with a step-by-step [tutorial](guide/tutorial-real-estate-commercial.md) that builds an acquisition model from scratch and writes a deal memo as a PDF. The models support one decision under the stated assumptions; they are not investment advice, and guidance will be added in a future version of 8ball. See [commercial real estate templates](guide/build-a-model.md#commercial-real-estate-templates).
- **Functional beverage tutorial.** Build, run and judge a small drink launch model step by step, in the desktop app or the CLI: [tutorial](guide/tutorial-beverage.md).

## 7.0.0-rc.1

- **Nail-industry templates.** Six ready-made models for gel and polish brands and nail salons: a gel polish launch decision tree, salon unit economics (commission or booth rent, gel price), a press-on nail subscription, a seasonal shade order from a sales forecast, a second-location decision with scenarios, and when to switch to a reformulated gel before an ingredient restriction applies. In the desktop gallery under Beauty & cosmetics. See [nail-industry templates](guide/build-a-model.md#nail-industry-templates).

## 6.0.0-rc.1

- **Text values.** Formulas can produce text: `&`, `IF` with text branches, `LEFT`/`MID`/`RIGHT`, `UPPER`/`LOWER`/`TRIM`, `TEXT`, `VALUE`, and text keys in lookups. A text output is summarised as how often each value occurs, in the CLI, Python, R, reports and the desktop Results view. Lookup tables can hold text cells (`{ text: "..." }`). See [build a model](guide/build-a-model.md).
- **Excel import.** Text cells import as text instead of being refused, text that is provably a plain number is read as one, and `XLOOKUP` imports. Ranges read by aggregates become one shared input instead of a list of cells. See [Excel](guide/excel.md).
- **Desktop.** New views for fitting a distribution to data, the precision of results (bootstrap), scenario discovery, value of information, resampling a series, and turning expert judgement into a distribution. Every capability now has a desktop entry point ([parity table](parity.md)).

## 5.0.0-rc.1

- **Named scenarios.** Keep variants of a model (a downturn, a price rise) in its `scenarios` section instead of copies of the file. `8ball scenarios` runs them all with the same random numbers and compares them; `run --scenario` runs one. See [named scenarios](guide/decide.md#named-scenarios).
- **Model diff.** `8ball diff OLD NEW` lists what changed between two model files, one sentence per change. Also in the desktop History view. See [model diff](guide/share-and-report.md#model-diff).
- **More spreadsheet functions.** Conditional aggregates (`SUMIFS`, `COUNTIF`, …), `MATCH`, two-dimensional `INDEX`, `IFNA` and date functions (`DATE`, `EDATE`, `NETWORKDAYS`, …) work in model formulas and in imported workbooks. See [spreadsheet functions](guide/build-a-model.md#spreadsheet-functions).
- **Larger models.** A 100,000-formula model runs 10,000 trials in about 7 seconds and far less memory; large workbooks import much faster. See [large models](guide/build-a-model.md#large-models).
- **Every surface.** Scenarios and diff are in MCP, Python and R. The R package now wraps every analysis command, and [the parity table](parity.md) lists each capability's entry point on every surface.
- **Excel import fixes.** `SUM`, `COUNT`, `MIN` and `MAX` over ranges with no numbers import as 0, as in Excel.
- **Documentation.** The guide is split [by task](guide/README.md), every model section has a [reference page](reference/model/README.md), and the guide and reference examples run in CI.

## 4.0.0-rc.2

- **Run comparison.** `8ball compare` puts two or more saved runs side by side and marks differences beyond Monte Carlo error. Also in the desktop History view. See [compare scenarios](guide/share-and-report.md#compare-scenarios).
- **PDF and Excel reports.** `8ball report --pdf` and `--xlsx` write the report as a PDF or a results workbook with native charts. See [PDF report](guide/share-and-report.md#pdf-report) and [results workbook](guide/share-and-report.md#results-workbook).
- **Non-negative reconciliation.** `non_negative: true` keeps reconciled forecasts at or above zero. See [other reconciliation methods](guide/forecast.md#other-reconciliation-methods).
- **Faster automatic ARIMA (opt-in).** `--arima-search fast` refits one candidate instead of two. See [faster automatic ARIMA](guide/forecast.md#faster-automatic-arima-opt-in).
- **Excel import.** Text lookup keys that the table lacks, `#REF!` as a missing value (opt-in) and a second sample of workbooks. Shared formulas whose master cell is not the top-left cell now import with correct values. See [importing an Excel model](guide/excel.md#importing-an-excel-model).
- **Kendall's tau on large samples.** Above 1,000 rows a faster algorithm counts the pairs; 40,000 rows take milliseconds.

## 4.0.0-rc.1

- **Decision trees.** A `decision_tree` section and `8ball tree`: the best option at every decision, break-even probabilities and the value of perfect information. Also a desktop Tree view. See [decision trees](guide/decide.md#decision-trees).
- **Price elasticity and promotion lift.** `8ball estimate elasticity` and `estimate lift`, and `from_estimate` assumptions that draw from them. See [price elasticity and promotion lift](guide/analyse.md#price-elasticity-and-promotion-lift).
- **Desktop.** End-to-end tests of the real app in CI on Linux and Windows; the problems list shows warnings next to errors; the dark theme meets colour-contrast checks.

## 3.0.0-rc.3

- **Data preparation.** A data entry's `prepare:` steps compute, recode, filter, sort, aggregate, pivot, rename and fill columns. Also `8ball data prepare` and the desktop Data → Prepare view. See [preparing data](data-sources.md#preparing-data).
- **Statistics follow-ups.** Tukey and Dunn post-hoc pairs, one-sided tests, and linear and logistic regression (`8ball regress`). See [hypothesis tests](guide/analyse.md#hypothesis-tests-on-data-columns) and [regression](guide/analyse.md#regression-on-data-columns).
- **New distributions.** Johnson SU, kernel density and mixtures. See [Johnson SU, kernel density and mixtures](guide/build-a-model.md#johnson-su-kernel-density-and-mixtures).
- **Forecast coverage of sums and means.** Backtests report how often the interval for a window's sum and mean held. See [check interval calibration](guide/forecast.md#check-interval-calibration).
- **Faster optimization with forecasts.** Forecast fits are shared across optimizer candidates.
- **Desktop.** Frontier progress with Cancel; keyboard and narrow-window improvements.

## 3.0.0-rc.2

- **Excel model import.** `8ball import-excel` turns a workbook into a model and reports every cell it could not convert exactly. Also in MCP, Python and the desktop. See [importing an Excel model](guide/excel.md#importing-an-excel-model).
- **Lookup tables and circular references.** Table inputs for `VLOOKUP`/`HLOOKUP`, and iterative calculation for circular formulas.
- **Beauty & cosmetics templates.** Six decision models for a beauty brand (two more, using estimates, came in 4.0.0-rc.1). See [beauty & cosmetics templates](guide/build-a-model.md#beauty--cosmetics-templates).
- **Easier desktop layout.** Analysis tabs grouped by task: Results, Forecasting, Decisions, Data.

## 3.0.0-rc.1

- **Public data sources.** Statistics agencies (SDMX, BLS), central banks and FX, holidays, weather, energy, a generic URL source and Wikipedia pageviews. Fetched data is kept as a snapshot with its metadata; `8ball data refresh` updates it. See [data sources](data-sources.md).
- **Holidays as forecast events, as-published backtests and frequency alignment.** `events_from`, `vintages: true` and `resample:`. See [aligning frequencies](data-sources.md#aligning-frequencies).
- **Fetched-data templates.** See [public data sources](guide/data.md#public-data-sources).
- **Desktop completeness.** Views for classification, decision tables and 2D simulation, data sources and more.
- **Fixes.** A safer spreadsheet reader; encrypted files decrypt on slow machines; the CLI no longer overflows its stack on Windows debug builds.

## 2.0.0-rc.1

- **Panels and backtests.** Forecast many series from one long-format file, refit at rolling origins and check interval coverage. See [forecast a panel](guide/forecast.md#forecast-a-panel), [refit at rolling origins](guide/forecast.md#refit-at-rolling-origins) and [check interval calibration](guide/forecast.md#check-interval-calibration).
- **Hierarchies.** Reconcile forecasts (bottom-up, top-down, middle-out, OLS, WLS, MinT) and forecast a hierarchy from leaf data. See [reconcile a hierarchy](guide/forecast.md#reconcile-a-hierarchy-bottom-up) and [forecast a hierarchy from data](guide/forecast.md#forecast-a-hierarchy-from-data).
- **Intermittent demand, ABC/XYZ, learned ensembles and data-quality findings.** See [intermittent demand](guide/forecast.md#intermittent-demand) and [ABC/XYZ classification](guide/analyse.md#abcxyz-classification).
- **Risk and finance.** VaR, CVaR and max drawdown on outputs, CVaR in optimization, efficient frontiers, price paths (GBM, mean-reverting, jump-diffusion), GARCH volatility and parallel CMA-ES islands. See [decide](guide/decide.md) and [process assumptions](guide/build-a-model.md#price-and-rate-paths-process-assumptions).
- **Decision tables and 2D simulation.** See [decision table and 2D simulation](guide/decide.md#decision-table-and-2d-simulation).
- **Hypothesis tests** on data columns. See [hypothesis tests](guide/analyse.md#hypothesis-tests-on-data-columns).
- **Encrypted files, Excel add-in, LAN sharing, R package.** See [encrypted files](guide/build-a-model.md#encrypted-model-and-data-files), [Excel add-in](guide/excel.md#excel-add-in), [LAN model sharing](guide/share-and-report.md#lan-model-sharing) and [agents and API](guide/agents-and-api.md).
- **Foundation models.** Chronos-Bolt Small and Chronos-2 Small with known-future covariates, both opt-in downloads.
- **Monitoring metrics.** Prometheus-compatible range queries. See [import monitoring metrics](guide/data.md#import-monitoring-metrics).
- **Fixes.** Holdout fitting uses only training data, which can change earlier rankings; optimization counts infinite trials as runs do; stricter panel input checks.

## 1.0.0-rc.1

The first public testing release.

- Monte Carlo, Latin hypercube and Sobol simulation with correlated assumptions, timelines, sensitivity analysis and self-contained reports.
- The `8ball/v0` YAML model format with diagnostics, a formatter, strict linting and a JSON Schema. See the [model reference](reference/model/README.md).
- Desktop app, classical and ARIMA forecasting, local Chronos-Bolt Tiny, optimization (grid, CMA-ES, NSGA-II, Bayesian) with constraints and chance requirements.
- CLI, MCP server and Python API; financial data connectors; local and cloud assistant providers; credentials in the OS keychain.
