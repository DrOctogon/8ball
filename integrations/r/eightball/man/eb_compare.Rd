\name{eb_compare}
\alias{eb_compare}
\title{Compare saved runs}
\description{
Runs \code{8ball compare}: each output's mean, median, standard deviation, P5, P95 and certainty in
two or more runs, the difference of each from the first and whether it is beyond Monte Carlo error.
}
\usage{
eb_compare(runs, model = NULL)
}
\arguments{
  \item{runs}{Runs, the first being the baseline: \code{eb_run()} results, result JSON files (\code{8ball run --json} output or a \code{run --out} folder) or, with \code{model}, history entries.}
  \item{model}{Model file whose history holds the entries named in \code{runs}.}
}
\value{
A list: \code{comparison}, a data frame (\code{output}, \code{stat}, \code{run}, \code{value},
\code{delta} from the first run, \code{std_error}, \code{beyond_error}), \code{runs} and \code{raw}.
}
\examples{
\dontrun{
m <- "templates/futura-apartments.8ball.yaml"
eb_compare(list(eb_run(m, seed = 1), eb_run(m, seed = 2)))$comparison
}
}
