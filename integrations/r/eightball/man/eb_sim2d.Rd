\name{eb_sim2d}
\alias{eb_sim2d}
\title{Two-dimensional simulation}
\description{
Runs \code{8ball sim2d}: the \code{uncertain} assumptions are drawn \code{outer} times and held
fixed while the rest of the model is simulated for \code{inner} trials, separating uncertainty from
variability.
}
\usage{
eb_sim2d(model, uncertain, outer = NULL, inner = NULL, seed = NULL)
}
\arguments{
  \item{model}{Path to a \code{.8ball.yaml} file, or YAML text.}
  \item{uncertain}{Names of the uncertainty assumptions.}
  \item{outer}{Outer draws (default 50).}
  \item{inner}{Trials per outer draw (default 1000).}
  \item{seed}{Random seed.}
}
\value{
A list: \code{outputs}, a data frame of the spread of each output's mean over the outer draws
(\code{mean_p05}, \code{mean_p50}, \code{mean_p95}), and \code{raw} with every outer sample.
}
\examples{
\dontrun{
eb_sim2d("templates/inventory-order.8ball.yaml", "demand", outer = 20, inner = 500, seed = 1)$outputs
}
}
