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

**Desktop.** Choose **Forecasting → Time series**, press **Open data…** and pick
`templates/data/promo-price-demand.csv`. Set **Value** to `units` and **Time** to `month`.

8ball compares forecasting methods on months it has held back. **Validation** says
*Automatic (hold back the last quarter)*: with 72 observations the last 12 months are held back,
and the line above the method table reads "ranked by RMSE (holdout, 12)". A series with fewer
than 24 observations is ranked on the data it was fitted to instead, and the view says so.

**Command line.** The same ranking, with the last 12 months held back:

```sh run
8ball forecast templates/data/promo-price-demand.csv --value units --validation holdout:12 --horizon 6
# => units · 72 observations
```

## 2. Add the price as a driver

**Desktop.** Under **Regressors**, tick **price**. The method table now includes **Standard
regression**, and **Regression with ARIMA errors** appears once you tick **Regression with ARIMA
errors** next to the regression options. A driver's own future values are forecast with its best
method; under *Driver values for the forecast periods* you see them month by month.

Price enters the forecast, so a wrong price forecast moves the demand forecast. If a driver
cannot be forecast (too few values, or a gap in the horizon), the message appears next to the
regressor row naming the driver.

**Command line.**

```sh run
8ball forecast templates/data/promo-price-demand.csv --value units --regressor price --methods regression,regression_arima --arima 1,0,0 --arima-constant --validation holdout:12 --horizon 6
# => Standard regression
```

## 3. Read the coefficients

**Desktop.** The panel for the starred method is a coefficient table: the price coefficient, its
standard error, and *z* and *p* for regression with ARIMA errors (*t* for standard regression).
The price coefficient is about −187 units a month for each dollar. The ARIMA errors absorb the
month-to-month persistence, so the standard error is honest where plain regression's would be
too small.

**Command line.**

```sh run
8ball forecast templates/data/promo-price-demand.csv --value units --regressor price --methods regression_arima --arima 1,0,0 --arima-constant --horizon 6
# => -187.0854
```

## 4. Read the interval and its coverage

**Desktop.** The **Forecast** table gives each month's forecast with its low and high. The
**Interval coverage** panel says how often past actuals fell inside the interval. Under holdout
validation it is measured for the total and the average over the window; choose **Rolling
windows** under **Validation** to measure it month by month. "Not measured" means the validation
did not test it. A 95% interval that covered 85% of past months is too narrow: take it as a
lower bound on the uncertainty.

## 5. Use the forecast in a model

**Desktop.** Under the Forecast table, choose what to take in **Use**: the **Total of the
forecast**, the **Average per period**, **Each period**, or one period, then press **Use in
model**. The data file's path is saved relative to the model. The model gets a `forecasts:` entry
and assumptions with `from_forecast`.

The **Promo price demand** template (**Templates → Forecasting & data**) does this and goes on
to the order decision. Open it, then **Run**.

**Command line.**

```sh run
8ball run --seed 7 templates/promo-price-demand.8ball.yaml
# => planned_units
```

From here, see [Forecasting](forecast.md) for every method and option, and
[Build a model](build-a-model.md) for what to do with the assumption.
