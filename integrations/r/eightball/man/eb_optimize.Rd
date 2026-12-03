\name{eb_optimize}
\alias{eb_optimize}
\title{Optimize decision variables under uncertainty}
\description{
Runs \code{8ball optimize} on a model with \code{decisions} and an \code{optimize} section.
}
\usage{
eb_optimize(model, algorithm = NULL, max_candidates = NULL, trials = NULL, seed = NULL, ...)
}
\arguments{
  \item{model}{Path to a \code{.8ball.yaml} file, or YAML text.}
  \item{algorithm}{\code{"auto"}, \code{"cma-es"}, \code{"nsga2"} or \code{"bayes"}
    (default: the model's \code{optimize.algorithm}).}
  \item{max_candidates}{Simulated candidates to try at most.}
  \item{trials}{Trials per candidate (default: adaptive).}
  \item{seed}{Random seed.}
  \item{...}{Other \code{8ball optimize} options by name, e.g. \code{apply = "best.8ball.yaml"}.}
}
\value{
A list with
\item{candidates}{Data frame of every simulated candidate: \code{id}, one column per decision,
  \code{objective_1}, \ldots, \code{feasible}, \code{trials}.}
\item{best}{The best feasible candidate (one row; single objective), or \code{NULL}.}
\item{pareto}{The Pareto-optimal feasible candidates (several objectives), or \code{NULL}.}
\item{method, seed, warnings}{Search method, seed and warnings.}
\item{raw, json}{The parsed JSON and its text.}
}
\examples{
\dontrun{
o <- eb_optimize("templates/inventory-order.8ball.yaml", seed = 1)
o$best
}
}
