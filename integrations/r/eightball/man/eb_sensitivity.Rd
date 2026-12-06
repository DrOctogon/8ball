\name{eb_sensitivity}
\alias{eb_sensitivity}
\title{Variance-based (Sobol) sensitivity}
\description{
Runs \code{8ball sensitivity}: first-order and total Sobol indices of every output.
}
\usage{
eb_sensitivity(model, samples = NULL, seed = NULL)
}
\arguments{
  \item{model}{Path to a \code{.8ball.yaml} file, or YAML text.}
  \item{samples}{Base sample size N (cost: N x (assumptions + 2) model evaluations; default 8192).}
  \item{seed}{Random seed.}
}
\value{
A list: \code{indices}, a data frame (\code{output}, \code{assumption}, \code{first_order},
\code{total}), and \code{raw}.
}
\examples{
\dontrun{
eb_sensitivity("templates/futura-apartments.8ball.yaml", samples = 1024, seed = 1)$indices
}
}
