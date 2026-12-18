# Tutorial: forecast demand from a price plan

A brand must tell its contract manufacturer in November how many units to make for January to
June, and it plans to raise the list price from 22.50 to 24.00. Monthly demand follows the shelf
price, but what price does not explain (competitors, weather, distribution) lingers from one
month to the next. In this tutorial you forecast the demand with price as a driver, check the
forecast against months it has not seen, read the interval, and put the forecast into a model
that decides the order. Plan for about 30 minutes.

Each step shows the desktop app first and then the same step on the command line. The command
blocks are run by the documentation tests, so their output is the output you will see.

**What you need:** the desktop app, or the `8ball` command built from a source checkout (see
[Getting started](getting-started.md)). Run the commands in a folder that contains the 8ball
`templates/` folder, for example the repository root. The data, `promo-price-demand.csv`, is
synthetic: 72 months of units and list price from January 2019. Replace it with your own.

## 1. Open the series

**Desktop.** Choose **Forecasting → Time series**, press **Open data file…** and pick
`templates/data/promo-price-demand.csv`. Set **Value** to `units` and **Time** to `month`.

8ball compares forecasting methods on months it has held back. **Validation** says
*Automatic (hold back the last quarter)*: with 72 observations the last 12 months are held back,
and the line above the method table reads "ranked by RMSE (holdout, 12)". A series with fewer
than 24 observations is ranked in-sample, on the data the methods were fitted to, and the view
says so.

**Command line.** The same ranking, with the last 12 months held back:

```sh run
8ball forecast templates/data/promo-price-demand.csv --value units --validation holdout:12 --horizon 6
# => units · 72 observations
```

## 2. Add the price as a driver

**Desktop.** Under **Regressors**, tick **price**. The method table now includes **Standard
regression**. Tick **Regression with ARIMA errors** next to the regression options to rank that
method too: it fits the price effect and lets the leftover demand shocks persist from month to
month. Both regressions join the ranking, but on the 12 held-back months Holt-Winters, which
ignores price, ranks first (RMSE 248 against 294 for standard regression). A forecast that
ignores price cannot answer a price plan, so click the **Standard regression** row: it pins that
method and shows its coefficient table, the price coefficient with its *t* and *p*. Press
**Compare all methods** to go back. Under *Driver values for the forecast periods* you see
the price month by month: price is itself forecast with its own best method.

If a driver cannot be forecast (too few values, or a gap in the horizon), the message appears
next to that driver in the regressor row.

**Command line.**

```sh run
8ball forecast templates/data/promo-price-demand.csv --value units --regressor price --methods regression,regression_arima --validation holdout:12 --horizon 6
# => Standard regression
```

## 3. Fix the error model

The automatic search picks a complicated error model here. The price plan is easier to trust with a
simple one that is read off the regression residuals: AR(1) errors with a mean.

**Desktop.** Open the **Promo price demand** template (**Templates → Forecasting & data**) and
choose **Forecasting → Time series**. The view loads the model's forecast `demand_fc`: units with
price as the driver, the order (1, 0, 0) with a constant, and Rolling windows validation. The
**Coefficients, regression with ARIMA errors** panel lists the price coefficient, about −187
units a month for each dollar, with its standard error and *z* and normal *p*. The ARIMA errors
absorb the month-to-month persistence, so the standard error is honest where plain regression's
would be too small.

**Command line.**

```sh run
8ball forecast templates/data/promo-price-demand.csv --value units --regressor price --methods regression_arima --arima 1,0,0 --arima-constant --horizon 6
# => -187.0854
```

## 4. Read the interval and its coverage

**Desktop.** The **Forecast** table gives each month's forecast with its low and high. The
**Interval coverage** panel says how often past actuals fell inside the interval, per level, and
for the total and the average over each held-back window. Rolling windows measures it; a plain
holdout measures only the totals; in-sample validation measures nothing and the panel says
"Not measured" and what to choose. With a driver, Rolling windows needs **Regression with ARIMA
errors** ticked, because the engine cannot refit plain regression on each window: the option is
disabled with that reason until you tick it. A 95% interval that covered 85% of past months is
too narrow: take it as a lower bound on the uncertainty.

**Command line.**

```sh run
8ball forecast templates/data/promo-price-demand.csv --value units --regressor price --methods regression_arima --arima 1,0,0 --arima-constant --validation holdout:12 --horizon 6
# => backtest coverage
```

## 5. Use the forecast in a model

**Desktop.** Above the Forecast table, choose what to take in **Use**: the **Total of the
forecast**, the **Average per period**, the **Last period**, **Each period**, or one period, then
press **Use in model**. For a forecast that is already in the model, as here, 8ball says it uses
the forecast *as saved* in the model: its horizon and settings, not what you changed on screen.
For a data file, the model gets a `forecasts:` entry and data entries whose paths are relative to
the model once it is saved.

The template does this and goes on to the order decision: its assumption
`units_at_forecast_prices` is the sum of `demand_fc`. Press **Run**.

**Command line.**

```sh run
8ball run --seed 7 templates/promo-price-demand.8ball.yaml
# => planned_units
```

From here, see [Forecasting](forecast.md) for every method and option, and
[Build a model](build-a-model.md) for what to do with the assumption.
