\name{eb_fit}
\alias{eb_fit}
\title{Fit distributions to data}
\description{
Runs \code{8ball fit}: ranks candidate distributions for a column of data.
}
\usage{
eb_fit(data, column = NULL, families = NULL, rank = NULL, top = NULL)
}
\arguments{
  \item{data}{Data file path (CSV/TSV, Excel/ODS, JSON, Parquet, SQLite), a data frame or a numeric vector (written to a temporary CSV).}
  \item{column}{Column to fit (default: the first numeric column).}
  \item{families}{Families to try (default: all that suit the data).}
  \item{rank}{Ranking statistic: \code{anderson-darling} (default), \code{ks}, \code{aic}, ...}
  \item{top}{Number of fits to return (default 5).}
}
\value{
A list: \code{fits}, a data frame (\code{family}, \code{dist}: the fitted distribution as JSON,
which is also YAML to paste into an assumption, \code{log_likelihood}, \code{aic}, \code{bic}, \code{ks},
\code{anderson_darling}, ...), \code{column}, \code{n} and \code{raw}.
}
\examples{
\dontrun{
eb_fit("templates/data/spare-parts.csv", top = 3)$fits
}
}
