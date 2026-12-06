\name{eb_report}
\alias{eb_report}
\title{Write a report (HTML, PDF or Excel workbook)}
\description{
Runs a model and writes a report (\code{8ball report}). The file's extension picks the format:
\code{.pdf} writes the PDF report (vector charts, embedded font), \code{.xlsx} the results workbook
(inputs, assumptions, output statistics and percentiles, sensitivity, native charts), anything else a
self-contained HTML report.
}
\usage{
eb_report(model, file, trials = NULL, seed = NULL, scenario = NULL)
}
\arguments{
  \item{model}{Path to a \code{.8ball.yaml} file, or YAML text.}
  \item{file}{Path of the report to write: \code{.pdf}, \code{.xlsx} or HTML.}
  \item{trials}{Number of trials (default: the model's settings).}
  \item{seed}{Random seed.}
  \item{scenario}{Name of a scenario of the model to report on instead of the base model.}
}
\value{
The normalized path of the report, invisibly.
}
\examples{
\dontrun{
eb_report("templates/futura-apartments.8ball.yaml", "futura.html", seed = 1)
eb_report("templates/futura-apartments.8ball.yaml", "futura.pdf", seed = 1)
eb_report("templates/futura-apartments.8ball.yaml", "futura.xlsx", seed = 1)
}
}
