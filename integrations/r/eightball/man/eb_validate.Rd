\name{eb_validate}
\alias{eb_validate}
\title{Validate a model}
\description{
Parses and validates a model (\code{8ball validate}) without stopping on problems.
}
\usage{
eb_validate(model, strict = FALSE)
}
\arguments{
  \item{model}{Path to a \code{.8ball.yaml} file, or YAML text.}
  \item{strict}{Treat warnings as errors.}
}
\value{
A list with \code{ok} (logical), \code{diagnostics} (data frame with \code{severity},
\code{code}, \code{path}, \code{message}; empty when clean), \code{parse_error} (message or
\code{NULL}) and \code{content_hash}.
}
\examples{
\dontrun{
eb_validate("templates/futura-apartments.8ball.yaml")$ok
}
}
