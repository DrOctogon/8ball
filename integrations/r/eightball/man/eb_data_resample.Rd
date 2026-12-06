\name{eb_data_resample}
\alias{eb_data_resample}
\title{Resample a dated series}
\description{
Runs \code{8ball data resample}: downsamples a dated series to calendar periods, as a data entry's
\code{resample:} does. Weeks are labelled by their last day, months, quarters and years by their first.
}
\usage{
eb_data_resample(data, to, how, time = NULL, value = NULL, sheet = NULL, week_end = NULL)
}
\arguments{
  \item{data}{Data file path (CSV/TSV, Excel/ODS, JSON, Parquet, SQLite), a data frame or a numeric vector (written to a temporary CSV).}
  \item{to}{\code{"daily"}, \code{"weekly"}, \code{"monthly"}, \code{"quarterly"} or \code{"yearly"}.}
  \item{how}{\code{"sum"}, \code{"mean"}, \code{"last"}, \code{"first"}, \code{"max"} or \code{"min"}.}
  \item{time}{Time column (default: the first column of dates).}
  \item{value}{Value column (default: the first numeric column).}
  \item{sheet}{Sheet or SQLite table/query of a multi-table file.}
  \item{week_end}{Last day of a week with \code{to = "weekly"} (\code{"mon"} ... \code{"sun"}, default \code{"sun"}).}
}
\value{
A data frame of the time column and the value column (missing for periods without values), with
a \code{frequency} attribute.
}
\examples{
\dontrun{
eb_data_resample("templates/data/daily-shop-sales.csv", "monthly", "sum")
}
}
