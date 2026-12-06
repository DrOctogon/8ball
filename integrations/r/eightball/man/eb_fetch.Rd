\name{eb_fetch}
\alias{eb_fetch}
\title{Download a public time series}
\description{
Runs \code{8ball fetch}: one series from FRED, the World Bank, SEC EDGAR, SDMX agencies, BLS, the US
Treasury, NASA POWER, Open-Meteo, EIA, ... (see \code{eb_data_sources()}). Needs the network.
}
\usage{
eb_fetch(source, ..., out = NULL)
}
\arguments{
  \item{source}{Source, as the CLI names it: \code{"fred"}, \code{"world-bank"}, \code{"sdmx"}, \code{"url"}, ...}
  \item{...}{The source's arguments: unnamed ones are positional (\code{"GDP"} for FRED), named ones are flags (\code{vintage = "2020-01-01"}).}
  \item{out}{CSV file to write (default: return the series).}
}
\value{
With \code{out}, the normalized path of the CSV file, invisibly; otherwise the fetched series
(labels, values and metadata) as a list.
}
\examples{
\dontrun{
eb_fetch("fred", "CPIAUCSL", out = "cpi.csv")
eb_fetch("world-bank", "US", "NY.GDP.MKTP.CD")
}
}
