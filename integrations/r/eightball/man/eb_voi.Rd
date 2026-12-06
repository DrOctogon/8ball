\name{eb_voi}
\alias{eb_voi}
\title{Value of information}
\description{
Runs \code{8ball voi}: the expected value of perfect information (EVPI) about all uncertain
assumptions and of each one (EVPPI), for the model's decision alternatives.
}
\usage{
eb_voi(model, output, minimize = FALSE, levels = NULL, trials = NULL, seed = NULL)
}
\arguments{
  \item{model}{Path to a \code{.8ball.yaml} file, or YAML text.}
  \item{output}{Output whose mean the decision maximizes.}
  \item{minimize}{Minimize the mean instead.}
  \item{levels}{Grid points per continuous decision (default 5).}
  \item{trials}{Number of trials (default: the model's settings).}
  \item{seed}{Random seed.}
}
\value{
A list: \code{evpi}, \code{evppi} (a data frame: \code{assumption}, \code{value},
\code{share_of_evpi}), \code{alternatives} (decision values and \code{expected}) and \code{raw}.
}
\examples{
\dontrun{
eb_voi("templates/inventory-order.8ball.yaml", "profit", seed = 1)$evppi
}
}
