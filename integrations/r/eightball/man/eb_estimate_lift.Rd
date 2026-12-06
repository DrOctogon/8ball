\name{eb_estimate_lift}
\alias{eb_estimate_lift}
\title{Promotion lift}
\description{
Runs \code{8ball estimate lift}: the lift of each promotion over a baseline fitted to unpromoted
periods, and the dip after it.
}
\usage{
eb_estimate_lift(data, units, promotion, dip_periods = NULL, ...)
}
\arguments{
  \item{data}{Data file path (CSV/TSV, Excel/ODS, JSON, Parquet, SQLite), a data frame or a numeric vector (written to a temporary CSV).}
  \item{units}{Units sold column.}
  \item{promotion}{Promotion flag column (non-zero = promoted).}
  \item{dip_periods}{Periods after each promotion measured as the post-promotion dip (default 0).}
  \item{...}{Other options of the CLI command, by name (\code{max_candidates = 50} becomes \code{--max-candidates 50}).}
}
\value{
The parsed result: \code{promotions} (a data frame: start, end, units, baseline, lift, ...),
\code{average_lift}, \code{baseline} (with \code{coefficients} as a data frame) and \code{interpretation}.
}
\examples{
\dontrun{
eb_estimate_lift("templates/data/beauty-serum-weekly-sales.csv", "units", "promotion")$promotions
}
}
