\name{eb_diff}
\alias{eb_diff}
\title{What changed between two models}
\description{
Runs \code{8ball diff}: the semantic differences between two models, one sentence per change.
Formatting, comments and key order are not changes.
}
\usage{
eb_diff(old, new)
}
\arguments{
  \item{old}{The older model: a \code{.8ball.yaml} path or YAML text.}
  \item{new}{The newer model: a \code{.8ball.yaml} path or YAML text.}
}
\value{
A data frame, one row per change: \code{kind} (\code{added}, \code{removed}, \code{changed}),
\code{path} (e.g. \code{assumptions.churn}), \code{section}, \code{name} (\code{NA} for fields
that are not named entries), \code{summary} (the change in a sentence) and \code{detail}. Its
\code{counts} attribute holds the number of added, removed and changed entries.
}
\examples{
\dontrun{
d <- eb_diff("templates/saas-dcf.8ball.yaml", "templates/saas-dcf-scenarios.8ball.yaml")
d$summary
}
}
