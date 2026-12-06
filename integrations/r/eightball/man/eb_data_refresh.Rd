\name{eb_data_refresh}
\alias{eb_data_refresh}
\title{Refresh fetched data snapshots}
\description{
Runs \code{8ball data refresh}: fetches the \code{fetch:} request of the model's data entries and
rewrites their snapshot files. Runs never fetch; this does. Needs the network.
}
\usage{
eb_data_refresh(model, names = NULL)
}
\arguments{
  \item{model}{Path to a \code{.8ball.yaml} file, or YAML text.}
  \item{names}{Data entries to refresh (default: every entry with \code{fetch:}).}
}
\value{
A data frame, one row per refreshed entry: \code{name}, \code{values}, \code{fetched_at},
\code{attribution}.
}
\examples{
\dontrun{
eb_data_refresh("templates/cpi-indexed-contract.8ball.yaml")
}
}
