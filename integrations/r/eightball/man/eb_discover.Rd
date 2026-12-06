\name{eb_discover}
\alias{eb_discover}
\title{Scenario discovery (PRIM)}
\description{
Runs \code{8ball discover}: which assumption ranges produce an outcome of interest, e.g. a loss
(\code{below = 0}).
}
\usage{
eb_discover(model, output, below = NULL, above = NULL, min_coverage = NULL, trials = NULL, seed = NULL)
}
\arguments{
  \item{model}{Path to a \code{.8ball.yaml} file, or YAML text.}
  \item{output}{Output to explain.}
  \item{below}{Trials with the output below this value are of interest.}
  \item{above}{Or above this value.}
  \item{min_coverage}{Smallest share of the interesting trials the suggested box keeps (default 0.5).}
  \item{trials}{Number of trials (default: the model's settings).}
  \item{seed}{Random seed.}
}
\value{
A list: \code{trajectory}, a data frame of the peeling boxes (\code{coverage}, \code{density},
\code{support}, \code{restricted}: the number of restricted assumptions), \code{suggested}, a data frame of
the suggested box's limits, \code{base_rate} and \code{raw}.
}
\examples{
\dontrun{
eb_discover("templates/inventory-order.8ball.yaml", "profit", below = 20000, seed = 1)$suggested
}
}
