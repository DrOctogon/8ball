\name{eb_frontier}
\alias{eb_frontier}
\title{Efficient frontier between two objectives}
\description{
Runs \code{8ball frontier}: the first objective optimized under evenly spaced bounds on the second
(the model's second objective, or its first requirement's statistic). Infeasible and dominated points are
dropped.
}
\usage{
eb_frontier(model, points = NULL, max_candidates = NULL, trials = NULL, islands = NULL, seed = NULL, ...)
}
\arguments{
  \item{model}{Path to a \code{.8ball.yaml} file, or YAML text.}
  \item{points}{Points on the frontier: the two ends plus evenly spaced bounds.}
  \item{max_candidates}{Simulated candidates per point.}
  \item{trials}{Number of trials (default: the model's settings).}
  \item{islands}{Parallel CMA-ES populations per point.}
  \item{seed}{Random seed.}
  \item{...}{Other options of the CLI command, by name (\code{max_candidates = 50} becomes \code{--max-candidates 50}).}
}
\value{
A list: \code{points}, a data frame (decision values, \code{objective_1}, \code{objective_2},
\code{bound}, \code{feasible}), \code{objectives} and \code{raw}.
}
\examples{
\dontrun{
eb_frontier("templates/cvar-allocation.8ball.yaml", points = 6, seed = 1)$points
}
}
