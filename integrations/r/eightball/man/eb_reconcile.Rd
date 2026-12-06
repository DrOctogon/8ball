\name{eb_reconcile}
\alias{eb_reconcile}
\title{Reconcile hierarchical forecasts}
\description{
Runs \code{8ball reconcile}: makes forecasts coherent over a hierarchy (bottom-up, top-down,
middle-out, OLS, WLS, MinT).
}
\usage{
eb_reconcile(request, method = NULL, level = NULL, non_negative = FALSE)
}
\arguments{
  \item{request}{Path of a request JSON file, or the request as a list (\code{hierarchy}, \code{series}, optional \code{method}, \code{interval}, \code{level}), written to a temporary file.}
  \item{method}{Reconciliation method, overriding the request's: \code{bottom_up}, \code{top_down}, \code{middle_out}, \code{ols}, \code{wls_struct}, \code{wls_var} or \code{mint_shrink}.}
  \item{level}{Middle-out anchor depth (0 = roots).}
  \item{non_negative}{Constrain the reconciled forecasts to be at least 0.}
}
\value{
A list: \code{forecasts}, a data frame (\code{id}, \code{label}, \code{forecast}, \code{lower},
\code{upper}), \code{method}, \code{notes} and \code{raw}.
}
\examples{
\dontrun{
eb_reconcile("templates/reconcile-shops.json")$forecasts
}
}
