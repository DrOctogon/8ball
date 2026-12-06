\name{eb_data_prepare}
\alias{eb_data_prepare}
\title{Prepare data with steps}
\description{
Runs \code{8ball data prepare}: preparation steps (as a data entry's \code{prepare:}) on a data
file. The file is not changed.
}
\usage{
eb_data_prepare(data, steps, sheet = NULL)
}
\arguments{
  \item{data}{Data file path (CSV/TSV, Excel/ODS, JSON, Parquet, SQLite), a data frame or a numeric vector (written to a temporary CSV).}
  \item{steps}{The steps: a YAML or JSON file, or a list such as \code{list(list(filter = list(expr = "units > 0")))}.}
  \item{sheet}{Sheet or SQLite table/query of a multi-table file.}
}
\value{
The prepared table as a data frame, with attributes \code{total_rows} and \code{steps} (rows in and
out per step).
}
\examples{
\dontrun{
eb_data_prepare("templates/data/store-sales.csv",
                list(list(aggregate = list(by = list("store"),
                                           columns = list(total = list(column = "sales", how = "sum"))))))
}
}
