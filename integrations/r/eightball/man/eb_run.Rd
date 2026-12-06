\name{eb_run}
\alias{eb_run}
\title{Run a Monte Carlo simulation}
\description{
Runs \code{8ball run} on a model and returns its statistics as data frames.
}
\usage{
eb_run(model, trials = NULL, seed = NULL, sampling = NULL, decisions = NULL, scenario = NULL, ...)
}
\arguments{
  \item{model}{Path to a \code{.8ball.yaml} file, or the model's YAML text (written to a
    temporary file, so relative data paths in it resolve against \code{tempdir()}).}
  \item{trials}{Number of trials (default: the model's settings).}
  \item{seed}{Random seed; a fixed seed gives identical results.}
  \item{sampling}{\code{"monte-carlo"}, \code{"lhs"} or \code{"sobol"}.}
  \item{decisions}{Named numeric vector of decision values, e.g. \code{c(price = 550)}.}
  \item{scenario}{Name of a scenario in the model's \code{scenarios} section to run instead of
    the base model; the receipt names it. See \code{\link{eb_scenarios}}.}
  \item{...}{Other \code{8ball run} options by name (\code{out = "dir"}, \code{record = TRUE}).
    Underscores become dashes, \code{TRUE} gives a bare flag, \code{NULL}/\code{FALSE} omit it.}
}
\value{
A list with
\item{outputs}{Data frame, one row per output: \code{name}, \code{label}, summary statistics
  (\code{count}, \code{mean}, \code{median}, \code{std}, \code{variance}, \code{skewness},
  \code{kurtosis}, \code{coeff_of_variation}, \code{min}, \code{max}, \code{range},
  \code{mean_std_error}), percentiles \code{p0} \ldots \code{p100}, \code{certainty}
  (probability of the output's certainty range, \code{NA} if none), \code{var} and \code{cvar}
  (when the output declares \code{risk}).}
\item{assumptions}{The same statistics for the assumptions.}
\item{receipt}{Run receipt (seed, trials, engine version, hashes).}
\item{warnings}{Character vector of warnings.}
\item{raw}{The parsed JSON as a list.}
\item{json}{The JSON text.}
}
\details{
The \code{8ball} binary is found through \code{options(eightball.bin)}, then the
\code{EIGHTBALL_BIN} environment variable, then the \code{PATH}. A nonzero exit stops with the
command's error message.
}
\examples{
\dontrun{
r <- eb_run("templates/futura-apartments.8ball.yaml", trials = 10000, seed = 1)
r$outputs[, c("name", "mean", "p5", "p95", "certainty")]
}
}
