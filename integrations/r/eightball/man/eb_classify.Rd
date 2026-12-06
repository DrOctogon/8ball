\name{eb_classify}
\alias{eb_classify}
\title{ABC/XYZ classification and demand patterns}
\description{
Runs \code{8ball classify} on a long-format file (one row per item and period).
}
\usage{
eb_classify(data, id, value = NULL, time = NULL, sheet = NULL, a = NULL, b = NULL, x = NULL, y = NULL)
}
\arguments{
  \item{data}{Data file path (CSV/TSV, Excel/ODS, JSON, Parquet, SQLite), a data frame or a numeric vector (written to a temporary CSV).}
  \item{id}{Item identifier column.}
  \item{value}{Quantity or value column (default: the first numeric column).}
  \item{time}{Time column (default: detected).}
  \item{sheet}{Sheet or SQLite table/query of a multi-table file.}
  \item{a}{Cumulative-share cut-off for A (default 0.8).}
  \item{b}{Cumulative-share cut-off for B (default 0.95).}
  \item{x}{Coefficient-of-variation cut-off for X (default 0.5).}
  \item{y}{Coefficient-of-variation cut-off for Y (default 1).}
}
\value{
A data frame, one row per item: \code{id}, \code{periods}, \code{total}, \code{share},
\code{cumulative_share}, \code{abc}, \code{mean}, \code{cv}, \code{xyz}, \code{demand} (smooth, erratic,
intermittent, lumpy), \code{adi} and \code{cv2}; the parsed JSON in its \code{raw} attribute.
}
\examples{
\dontrun{
eb_classify("templates/data/store-sales.csv", id = "store")
}
}
