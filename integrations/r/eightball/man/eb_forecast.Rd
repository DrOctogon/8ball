\name{eb_forecast}
\alias{eb_forecast}
\title{Forecast time series}
\description{
Runs \code{8ball forecast}: ranks forecasting methods on the history and forecasts with the best.
}
\usage{
eb_forecast(data, horizon = 12, id = NULL, ...)
}
\arguments{
  \item{data}{A data file path (CSV, TSV, XLSX, ODS, JSON, Parquet or SQLite), a data frame
    (written to a temporary CSV) or a numeric vector (one series, column \code{value}).}
  \item{horizon}{Periods to forecast.}
  \item{id}{Long-format data: column that identifies each series (one row per series and period).}
  \item{...}{Other \code{8ball forecast} options by name, e.g. \code{value = "sales"},
    \code{time = "month"}, \code{methods = "holt_winters_additive,arima"}, \code{measure = "wape"},
    \code{validation = "holdout:12"}, \code{all = TRUE}, \code{regressor = c("price", "promo:1")}. With \code{methods = "regression_arima"} and
    \code{regressor} the regression has seasonal ARIMA errors (a fixed order with
    \code{arima = "1,0,0"}); its coefficients, standard errors, z and p are in
    \code{attr(x, "raw")$forecast$regression_arima}.}
}
\value{
A data frame with one row per series and period: \code{series} (column name or id),
\code{label} (time label), \code{method} (best method), \code{forecast}, \code{lower} and
\code{upper} (prediction interval). The parsed JSON is in \code{attr(x, "raw")}. Series of a
panel that could not be forecast are left out with a warning.
}
\examples{
\dontrun{
eb_forecast("templates/data/airline-passengers.csv", horizon = 12)
eb_forecast("templates/data/store-sales.csv", horizon = 6, id = "store")
eb_forecast(c(112, 118, 132, 129, 121, 135, 148, 148), horizon = 3)
}
}
