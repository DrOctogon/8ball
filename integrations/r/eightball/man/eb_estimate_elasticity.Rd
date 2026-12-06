\name{eb_estimate_elasticity}
\alias{eb_estimate_elasticity}
\title{Price elasticity of demand}
\description{
Runs \code{8ball estimate elasticity}: log-log regression of units on price, with optional
promotion, seasonality and holiday terms, on a sales history (one row per period in time order).
}
\usage{
eb_estimate_elasticity(data, units, price, promotion = NULL, depth = NULL, ...)
}
\arguments{
  \item{data}{Data file path (CSV/TSV, Excel/ODS, JSON, Parquet, SQLite), a data frame or a numeric vector (written to a temporary CSV).}
  \item{units}{Units sold column.}
  \item{price}{Price column.}
  \item{promotion}{Promotion flag column (non-zero = promoted).}
  \item{depth}{Promotion depth column (e.g. 0.2 for 20\% off).}
  \item{...}{Other options of the CLI command, by name (\code{max_candidates = 50} becomes \code{--max-candidates 50}).}
}
\value{
The parsed result: \code{elasticity} (estimate with standard error and confidence interval),
\code{regression} (with \code{coefficients} and \code{checks} as data frames) and \code{interpretation}.
}
\examples{
\dontrun{
eb_estimate_elasticity("templates/data/beauty-mascara-weekly-sales.csv", "units", "price",
                       promotion = "promotion", seasonality = "month")$elasticity
}
}
