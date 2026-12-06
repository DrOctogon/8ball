\name{eb_regress}
\alias{eb_regress}
\title{Linear and logistic regression}
\description{
Runs \code{8ball regress}: least squares (or binary logistic) regression of \code{y} on an intercept
and \code{x}; text columns are categorical (dummy coded).
}
\usage{
eb_regress(data, y, x, logistic = FALSE, reference = NULL, sheet = NULL)
}
\arguments{
  \item{data}{Data file path (CSV/TSV, Excel/ODS, JSON, Parquet, SQLite), a data frame or a numeric vector (written to a temporary CSV).}
  \item{y}{Outcome column.}
  \item{x}{Predictor columns.}
  \item{logistic}{Binary logistic regression instead of least squares.}
  \item{reference}{Reference level per categorical column, e.g. \code{c(region = "north")}.}
  \item{sheet}{Sheet or SQLite table/query of a multi-table file.}
}
\value{
The parsed result (\code{r2}, \code{n}, \code{interpretation}, ...) with \code{coefficients}
(\code{term}, \code{estimate}, \code{std_error}, \code{p_value}, \code{ci_low}, \code{ci_high}) and
\code{checks} as data frames.
}
\examples{
\dontrun{
eb_regress("templates/data/beauty-mascara-weekly-sales.csv", "units", c("price", "promotion"))$coefficients
}
}
