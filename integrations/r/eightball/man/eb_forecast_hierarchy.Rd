\name{eb_forecast_hierarchy}
\alias{eb_forecast_hierarchy}
\title{Forecast a hierarchy from leaf data}
\description{
Runs \code{8ball forecast-hierarchy}: forecasts every level of a hierarchy from a long-format file
of leaf series, simulates joint paths and reconciles them with intervals.
}
\usage{
eb_forecast_hierarchy(data, hierarchy, id, horizon = NULL, ...)
}
\arguments{
  \item{data}{Data file path (CSV/TSV, Excel/ODS, JSON, Parquet, SQLite), a data frame or a numeric vector (written to a temporary CSV).}
  \item{hierarchy}{Hierarchy edges: a CSV/JSON file with \code{parent} and \code{child}, or a data frame of them.}
  \item{id}{Series-id column of \code{data}.}
  \item{horizon}{Periods to forecast.}
  \item{...}{Other options of the CLI command, by name (\code{max_candidates = 50} becomes \code{--max-candidates 50}).}
}
\value{
A list: \code{forecasts}, a data frame of the reconciled forecasts of every node (\code{id},
\code{label}, \code{forecast}, \code{lower}, \code{upper}), \code{nodes} (id, number of leaves, method) and
\code{raw}.
}
\examples{
\dontrun{
eb_forecast_hierarchy("templates/data/shop-sales.csv", "templates/shop-hierarchy.csv", id = "store",
                      horizon = 3, seed = 1)$forecasts
}
}
