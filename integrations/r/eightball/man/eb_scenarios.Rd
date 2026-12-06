\name{eb_scenarios}
\alias{eb_scenarios}
\title{Run and compare a model's scenarios}
\description{
Runs \code{8ball scenarios}: the base model and every scenario of its \code{scenarios} section
with common random numbers (one seed, trials and sampling), compared with the base. Optionally
writes the scenario report as a PDF and/or Excel workbook.
}
\usage{
eb_scenarios(model, trials = NULL, seed = NULL, sampling = NULL, decisions = NULL,
             pdf = NULL, xlsx = NULL)
}
\arguments{
  \item{model}{Path to a \code{.8ball.yaml} file with a \code{scenarios} section, or YAML text.}
  \item{trials}{Trials of every run (default: the model's settings).}
  \item{seed}{Seed shared by every run (default: the model's, else one drawn for all runs).}
  \item{sampling}{\code{"monte-carlo"}, \code{"lhs"} or \code{"sobol"}.}
  \item{decisions}{Named numeric vector of decision values used in every run.}
  \item{pdf}{Path of a PDF scenario report to write (overrides, comparison, each run's outputs).}
  \item{xlsx}{Path of an Excel workbook to write (Scenarios, Comparison, a statistics sheet per run).}
}
\value{
A list with
\item{comparison}{Data frame, one row per output, statistic (\code{mean}, \code{median},
  \code{std}, \code{p5}, \code{p95}, \code{certainty}) and run (\code{scenario}; the base is
  \code{"base"}): \code{value}, \code{delta} (difference from the base), \code{std_error} of the
  difference and \code{beyond_error} (\code{TRUE} when the difference exceeds 1.96 standard errors,
  treating runs as independent, which is conservative for runs sharing random numbers; \code{NA}
  where not tested).}
\item{scenarios}{Data frame of the runs: \code{name}, \code{description} and \code{overrides} in
  words.}
\item{seed}{The seed every run used.}
\item{trials}{Trials per run.}
\item{raw}{The parsed JSON as a list.}
\item{json}{The JSON text.}
}
\examples{
\dontrun{
s <- eb_scenarios("templates/saas-dcf-scenarios.8ball.yaml", seed = 1)
subset(s$comparison, output == "enterprise_value" & stat == "mean")
}
}
