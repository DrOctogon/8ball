\name{eb_bootstrap}
\alias{eb_bootstrap}
\title{Bootstrap precision of output statistics}
\description{
Runs \code{8ball bootstrap}: standard errors and confidence intervals of an output's mean, median,
standard deviation, percentiles, minimum and maximum.
}
\usage{
eb_bootstrap(model, output, method = NULL, samples = NULL, confidence = NULL, trials = NULL, seed = NULL)
}
\arguments{
  \item{model}{Path to a \code{.8ball.yaml} file, or YAML text.}
  \item{output}{Output to analyse.}
  \item{method}{\code{"resample"} (one simulation's trials, default) or \code{"multi-sim"} (repeated simulations).}
  \item{samples}{Bootstrap samples (default 200).}
  \item{confidence}{Confidence level (default 0.95).}
  \item{trials}{Number of trials (default: the model's settings).}
  \item{seed}{Random seed.}
}
\value{
A list: \code{stats}, a data frame (\code{stat}, \code{estimate}, \code{std_error}, \code{lower},
\code{upper}), and \code{raw}.
}
\examples{
\dontrun{
eb_bootstrap("templates/futura-apartments.8ball.yaml", "profit", seed = 1)$stats
}
}
