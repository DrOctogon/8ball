\name{eb_data_sources}
\alias{eb_data_sources}
\title{Admitted public data sources}
\description{
Runs \code{8ball data sources}: the sources \code{fetch} can use, with their terms.
}
\usage{
eb_data_sources()
}
\value{
A data frame, one row per source: \code{name}, \code{publisher}, \code{terms_url}, \code{key}
(\code{none}, \code{optional}, \code{required}), \code{key_env}, \code{licence}, \code{attribution},
\code{cadence_days}.
}
\examples{
\dontrun{
eb_data_sources()[, c("name", "key", "licence")]
}
}
