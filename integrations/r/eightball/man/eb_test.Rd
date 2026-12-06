\name{eb_test}
\alias{eb_test}
\title{Hypothesis tests on data columns}
\description{
Runs \code{8ball test}: t-tests, rank tests, ANOVA and Kruskal-Wallis with post-hoc comparisons
(Tukey, Dunn), chi-square and correlation tests.
}
\usage{
eb_test(data, kind, value, group = NULL, value2 = NULL, ...)
}
\arguments{
  \item{data}{Data file path (CSV/TSV, Excel/ODS, JSON, Parquet, SQLite), a data frame or a numeric vector (written to a temporary CSV).}
  \item{kind}{Test: \code{t}, \code{paired_t}, \code{one_sample_t}, \code{mann_whitney}, \code{wilcoxon}, \code{anova}, \code{kruskal}, \code{tukey}, \code{dunn}, \code{chi_square}, \code{pearson}, \code{spearman}, \code{kendall}, ...}
  \item{value}{Numeric column (categorical for chi-square).}
  \item{group}{Grouping column (second categorical column for chi-square).}
  \item{value2}{Second column: paired measurement, correlation partner, or the second sample.}
  \item{...}{Other options of the CLI command, by name (\code{max_candidates = 50} becomes \code{--max-candidates 50}).}
}
\value{
The parsed result: \code{statistic}, \code{p_value}, \code{effect_size}, ... with \code{samples},
\code{pairwise} (post-hoc tests) and \code{checks} as data frames.
}
\examples{
\dontrun{
eb_test("templates/data/store-sales.csv", "tukey", "sales", group = "store")$pairwise
}
}
