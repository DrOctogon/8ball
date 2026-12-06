\name{eb_report}
\alias{eb_report}
\title{Write an HTML report}
\description{
Runs a model and writes a self-contained HTML report (\code{8ball report}).
}
\usage{
eb_report(model, file, trials = NULL, seed = NULL, scenario = NULL)
}
\arguments{
  \item{model}{Path to a \code{.8ball.yaml} file, or YAML text.}
  \item{file}{Path of the HTML file to write.}
  \item{trials}{Number of trials (default: the model's settings).}
  \item{seed}{Random seed.}
  \item{scenario}{Name of a scenario of the model to report on instead of the base model.}
}
\value{The normalized path of the report, invisibly.}
\examples{
\dontrun{
eb_report("templates/futura-apartments.8ball.yaml", "futura.html", seed = 1)
}
}
