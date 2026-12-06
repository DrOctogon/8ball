\name{eb_tornado}
\alias{eb_tornado}
\title{Tornado (one-at-a-time) sensitivity}
\description{
Runs \code{8ball tornado}: each assumption is moved through the given percentiles while the others
stay at their medians, and every output's value is recorded.
}
\usage{
eb_tornado(model, percentiles = NULL)
}
\arguments{
  \item{model}{Path to a \code{.8ball.yaml} file, or YAML text.}
  \item{percentiles}{Percentiles (0-1) to move each assumption through (default 0.1 and 0.9; more give a spider chart).}
}
\value{
A list: \code{bars}, a data frame with one row per output and assumption (\code{output}, \code{base},
\code{assumption}, \code{swing} and the output at each percentile, e.g. \code{p10}, \code{p90}), and
\code{raw}, the parsed JSON.
}
\examples{
\dontrun{
t <- eb_tornado("templates/futura-apartments.8ball.yaml")
t$bars[order(-t$bars$swing), ]
}
}
