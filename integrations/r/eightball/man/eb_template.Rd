\name{eb_template}
\alias{eb_template}
\title{Copy an example model}
\description{
Copies a bundled example model (\code{<id>.8ball.yaml}) from the 8ball \code{templates}
directory, plus its \code{data/} folder when the model reads data. The \code{8ball} command
line has no template command, so the templates directory of an 8ball checkout or release
archive must be given.
}
\usage{
eb_template(id, dir = tempdir(),
            templates = getOption("eightball.templates", Sys.getenv("EIGHTBALL_TEMPLATES")))
}
\arguments{
  \item{id}{Template id, e.g. \code{"futura-apartments"}.}
  \item{dir}{Folder to copy into (created if needed).}
  \item{templates}{The 8ball \code{templates} directory; defaults to
    \code{options(eightball.templates)}, then the \code{EIGHTBALL_TEMPLATES} environment variable.}
}
\value{The path of the copied model file.}
\examples{
\dontrun{
options(eightball.templates = "~/8ball/templates")
m <- eb_template("futura-apartments")
eb_run(m, seed = 1)$outputs
}
}
