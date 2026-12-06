\name{eb_data_preview}
\alias{eb_data_preview}
\title{Preview a model's data entry}
\description{
Runs \code{8ball data preview}: a data entry of the model as a run reads it, after its
\code{prepare:} steps.
}
\usage{
eb_data_preview(model, entry, rows = NULL)
}
\arguments{
  \item{model}{Path to a \code{.8ball.yaml} file, or YAML text.}
  \item{entry}{Data entry name.}
  \item{rows}{Rows to return (default 10).}
}
\value{
The first rows as a data frame, with attributes \code{total_rows} and \code{steps} (rows in and out
per step).
}
\examples{
\dontrun{
eb_data_preview("templates/toledo-gas.8ball.yaml", "usage", rows = 5)
}
}
