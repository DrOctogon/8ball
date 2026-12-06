\name{eb_decision_table}
\alias{eb_decision_table}
\title{Decision table}
\description{
Runs \code{8ball decision-table}: an output statistic over a grid of one or two decision
variables, every cell with the same seed (common random numbers).
}
\usage{
eb_decision_table(model, vars, output, stat = NULL, points = NULL, trials = NULL, seed = NULL, ...)
}
\arguments{
  \item{model}{Path to a \code{.8ball.yaml} file, or YAML text.}
  \item{vars}{One or two decision variable names.}
  \item{output}{Output to report.}
  \item{stat}{Statistic: \code{mean} (default), \code{median}, \code{std}, \code{percentile} (with \code{p = }), \code{prob_above} / \code{prob_below} (with \code{threshold = }), \code{cvar}, ...}
  \item{points}{Values per variable (default 5).}
  \item{trials}{Number of trials (default: the model's settings).}
  \item{seed}{Random seed.}
  \item{...}{Other options of the CLI command, by name (\code{max_candidates = 50} becomes \code{--max-candidates 50}).}
}
\value{
A list: \code{table}, a data frame with one row per cell (the decision values and \code{value}),
\code{best} (the best cell's decisions), \code{best_value} and \code{raw}.
}
\examples{
\dontrun{
eb_decision_table("templates/inventory-order.8ball.yaml", "order_qty", "profit", seed = 1)$table
}
}
