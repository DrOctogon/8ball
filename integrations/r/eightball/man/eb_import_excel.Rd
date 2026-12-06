\name{eb_import_excel}
\alias{eb_import_excel}
\title{Import a spreadsheet model}
\description{
Runs \code{8ball import-excel}: turns a spreadsheet model (.xlsx, .xlsm, .xls, .ods) into an 8ball
model plus a conversion report listing every cell that is not converted exactly.
}
\usage{
eb_import_excel(workbook, out = NULL, outputs = NULL, sheet = NULL, uncertain = NULL, mark = NULL, iterate = FALSE, ref_as_missing = FALSE, force = FALSE)
}
\arguments{
  \item{workbook}{The workbook file.}
  \item{out}{Model file to write (default: next to the workbook, \code{<workbook stem>.8ball.yaml}).}
  \item{outputs}{Output cells, e.g. \code{"Model!C9"} (default: every formula cell on \code{sheet} that no other formula reads).}
  \item{sheet}{Sheet whose unread formula cells are the default outputs.}
  \item{uncertain}{Constant cells to import as assumptions, \code{"SHEET!A1=name:DIST"} (DIST in YAML).}
  \item{mark}{YAML or JSON file listing uncertain cells (\code{cell}, \code{name}, \code{dist}, \code{truncate}).}
  \item{iterate}{Import circular references as formulas solved by iteration.}
  \item{ref_as_missing}{Import \code{#REF!} as a missing value instead of refusing it.}
  \item{force}{Overwrite the model and report files if they exist.}
}
\value{
A list: \code{model} (path of the model written), \code{report_path}, \code{summary} (counts of
converted, approximated, folded, refused, ... cells), \code{cells} (a data frame of the cells not converted
exactly) and \code{raw}.
}
\examples{
\dontrun{
i <- eb_import_excel("model.xlsx", outputs = "Model!C9", uncertain = "Model!C5=units:{type: normal, mean: 35, sd: 3}")
eb_run(i$model)
}
}
