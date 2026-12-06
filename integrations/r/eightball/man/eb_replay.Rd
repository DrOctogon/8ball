\name{eb_replay}
\alias{eb_replay}
\title{Replay a run from its receipt}
\description{
Runs \code{8ball replay}: re-runs a simulation from the \code{receipt.json} of
\code{eb_run(model, out = dir)} and checks the results are identical.
}
\usage{
eb_replay(receipt, model)
}
\arguments{
  \item{receipt}{The \code{receipt.json} file.}
  \item{model}{The model file the receipt was produced from.}
}
\value{
A list: \code{identical}, \code{model_matches} (the model's hash equals the receipt's),
\code{same_platform} and \code{raw}.
}
\examples{
\dontrun{
eb_run("templates/futura-apartments.8ball.yaml", seed = 1, out = "run1")
eb_replay("run1/receipt.json", "templates/futura-apartments.8ball.yaml")$identical
}
}
