# R interface to the `8ball` command line: every function runs `8ball --json <command>`
# and turns the JSON into lists and data frames.

eb_bin <- function() {
  bin <- getOption("eightball.bin", Sys.getenv("EIGHTBALL_BIN"))
  if (!nzchar(bin)) bin <- Sys.which("8ball")
  if (!nzchar(bin) || !file.exists(bin)) {
    stop("8ball binary not found: install the 8ball CLI and put it on PATH, ",
         "or set options(eightball.bin = \"/path/to/8ball\") or the EIGHTBALL_BIN environment variable",
         call. = FALSE)
  }
  unname(bin)
}

# Named arguments become CLI flags: `max_candidates = 50` -> `--max-candidates 50`,
# TRUE -> bare flag, NULL/FALSE -> omitted, several values -> repeated flag.
eb_flags <- function(args) {
  out <- character()
  for (name in names(args)) {
    v <- args[[name]]
    if (is.null(v) || isFALSE(v)) next
    flag <- paste0("--", gsub("_", "-", name, fixed = TRUE))
    out <- c(out, if (isTRUE(v)) flag else as.vector(rbind(flag, as.character(v))))
  }
  out
}

# A model given as YAML text is written to a temporary file; a path is used as is.
eb_model_file <- function(model) {
  if (!is.character(model) || length(model) != 1L) stop("`model` must be a file path or YAML text", call. = FALSE)
  if (file.exists(model)) return(model)
  if (!grepl("\n", model, fixed = TRUE)) stop("model file not found: ", model, call. = FALSE)
  path <- tempfile("model-", fileext = ".8ball.yaml")
  writeLines(model, path, useBytes = TRUE)
  path
}

eb_exec <- function(args, allow_status = FALSE) {
  out <- tempfile()
  err <- tempfile()
  on.exit(unlink(c(out, err)))
  # system2 pastes args into a shell command line, so each one is shell-quoted.
  status <- system2(eb_bin(), shQuote(c("--json", args)), stdout = out, stderr = err)
  stdout <- paste(readLines(out, warn = FALSE, encoding = "UTF-8"), collapse = "\n")
  stderr <- paste(readLines(err, warn = FALSE, encoding = "UTF-8"), collapse = "\n")
  # Some commands exit nonzero with a JSON answer (invalid models, partly failed panels).
  if (status != 0L && !(allow_status && jsonlite::validate(stdout))) {
    msg <- trimws(stderr)
    diags <- tryCatch(jsonlite::fromJSON(stdout, simplifyVector = FALSE)$diagnostics, error = function(e) NULL)
    if (length(diags)) {
      msg <- paste(c(msg[nzchar(msg)], vapply(diags, function(d) paste0(d$path, ": ", d$message), "")), collapse = "\n")
    }
    if (!nzchar(msg)) msg <- trimws(stdout)
    stop("8ball ", args[1], " failed (exit ", status, "): ", msg, call. = FALSE)
  }
  stdout
}

eb_json <- function(text) jsonlite::fromJSON(text, simplifyVector = FALSE)

na_if_null <- function(x) if (is.null(x)) NA else x

eb_rbind <- function(rows) {
  if (!length(rows)) return(data.frame())
  cols <- unique(unlist(lapply(rows, names)))
  rows <- lapply(rows, function(r) {
    r <- lapply(r, na_if_null)
    r[setdiff(cols, names(r))] <- NA
    as.data.frame(r[cols], stringsAsFactors = FALSE, optional = TRUE)
  })
  do.call(rbind, rows)
}

eb_stats_frame <- function(items) {
  eb_rbind(lapply(items, function(o) {
    p <- o$percentiles
    pct <- stats::setNames(lapply(p, function(x) na_if_null(x[[2]])),
                           vapply(p, function(x) paste0("p", round(x[[1]] * 100, 4)), ""))
    c(list(name = o$name, label = na_if_null(o$label)), o$summary, pct,
      list(certainty = na_if_null(o$certainty$certainty),
           var = na_if_null(o$risk$var), cvar = na_if_null(o$risk$cvar)))
  }))
}

eb_run <- function(model, trials = NULL, seed = NULL, sampling = NULL, decisions = NULL, scenario = NULL, ...) {
  if (length(decisions)) decisions <- paste0(names(decisions), "=", decisions)
  text <- eb_exec(c("run", eb_model_file(model),
                    eb_flags(c(list(trials = trials, seed = seed, sampling = sampling, decision = decisions,
                                    scenario = scenario),
                               list(...)))))
  raw <- eb_json(text)
  list(outputs = eb_stats_frame(raw$outputs), assumptions = eb_stats_frame(raw$assumptions),
       receipt = raw$receipt, warnings = unlist(raw$warnings), raw = raw, json = text)
}

eb_report <- function(model, file, trials = NULL, seed = NULL, scenario = NULL) {
  eb_exec(c("report", eb_model_file(model),
            eb_flags(list(output = file, trials = trials, seed = seed, scenario = scenario))))
  invisible(normalizePath(file))
}

eb_scenarios <- function(model, trials = NULL, seed = NULL, sampling = NULL, decisions = NULL,
                         pdf = NULL, xlsx = NULL) {
  if (length(decisions)) decisions <- paste0(names(decisions), "=", decisions)
  text <- eb_exec(c("scenarios", eb_model_file(model),
                    eb_flags(list(trials = trials, seed = seed, sampling = sampling, decision = decisions,
                                  pdf = pdf, xlsx = xlsx))))
  raw <- eb_json(text)
  runs <- vapply(raw$comparison$runs, function(r) r$label, "")
  comparison <- eb_rbind(unlist(lapply(raw$comparison$outputs, function(o) {
    unlist(lapply(o$stats, function(s) {
      if (all(vapply(s$values, is.null, TRUE))) return(list())
      lapply(seq_along(runs), function(i) list(
        output = o$output, stat = s$stat, scenario = runs[[i]], value = na_if_null(s$values[[i]]),
        delta = na_if_null(s$deltas[[i]]), std_error = na_if_null(s$delta_std_errors[[i]]),
        beyond_error = na_if_null(s$beyond_error[[i]])))
    }), recursive = FALSE)
  }), recursive = FALSE))
  scenarios <- eb_rbind(lapply(raw$scenarios, function(s) list(
    name = s$name, description = na_if_null(s$description),
    overrides = paste(unlist(s$overrides), collapse = "; "))))
  list(comparison = comparison, scenarios = scenarios, seed = raw$seed, trials = raw$trials,
       raw = raw, json = text)
}

eb_diff <- function(old, new) {
  text <- eb_exec(c("diff", eb_model_file(old), eb_model_file(new)))
  raw <- eb_json(text)
  changes <- eb_rbind(lapply(raw$changes, function(c) c[c("kind", "path", "section", "name", "summary", "detail")]))
  attr(changes, "counts") <- unlist(raw$counts)
  changes
}

eb_optimize <- function(model, algorithm = NULL, max_candidates = NULL, trials = NULL, seed = NULL, ...) {
  text <- eb_exec(c("optimize", eb_model_file(model),
                    eb_flags(c(list(algorithm = algorithm, max_candidates = max_candidates,
                                    trials = trials, seed = seed), list(...)))))
  raw <- eb_json(text)
  candidates <- eb_rbind(lapply(raw$candidates, function(c) {
    obj <- stats::setNames(c$objectives, paste0("objective_", seq_along(c$objectives)))
    c(list(id = c$id), c$decisions, obj, list(feasible = c$feasible, trials = c$trials))
  }))
  # The CLI reports 0-based candidate indices.
  best <- if (!is.null(raw$best)) candidates[raw$best + 1L, , drop = FALSE]
  pareto <- if (length(raw$pareto)) candidates[unlist(raw$pareto) + 1L, , drop = FALSE]
  list(candidates = candidates, best = best, pareto = pareto, method = raw$method, seed = raw$seed,
       warnings = unlist(raw$warnings), raw = raw, json = text)
}

eb_forecast_rows <- function(series, labels, f) {
  if (is.null(f)) return(NULL)
  n <- length(f$forecast)
  data.frame(series = rep(series, n), label = unlist(labels), method = rep(na_if_null(f$best$method), n),
             forecast = unlist(lapply(f$forecast, na_if_null)), lower = unlist(lapply(f$lower, na_if_null)),
             upper = unlist(lapply(f$upper, na_if_null)), stringsAsFactors = FALSE)
}

eb_forecast <- function(data, horizon = 12, id = NULL, ...) {
  if (is.character(data) && length(data) == 1L) {
    file <- data
  } else {
    file <- tempfile("series-", fileext = ".csv")
    on.exit(unlink(file))
    utils::write.csv(if (is.data.frame(data)) data else data.frame(value = as.numeric(data)), file, row.names = FALSE)
  }
  text <- eb_exec(c("forecast", file, eb_flags(c(list(horizon = horizon, id = id), list(...)))),
                  allow_status = TRUE)
  raw <- eb_json(text)
  rows <- if (!is.null(raw$results)) {
    lapply(raw$results, function(s) eb_forecast_rows(s$series, raw$labels, s$forecast))
  } else if (!is.null(raw$summary)) {
    failed <- Filter(function(s) !is.null(s$error), raw$series)
    if (length(failed)) {
      warning(length(failed), " series not forecast: ",
              paste0(vapply(failed, function(s) paste0(s$id, " (", s$error, ")"), ""), collapse = "; "), call. = FALSE)
    }
    lapply(raw$series, function(s) eb_forecast_rows(s$id, s$labels, s$forecast))
  } else {
    list(eb_forecast_rows(raw$series, raw$labels, raw$forecast))
  }
  out <- do.call(rbind, rows)
  rownames(out) <- NULL
  attr(out, "raw") <- raw
  out
}

eb_validate <- function(model, strict = FALSE) {
  raw <- eb_json(eb_exec(c("validate", eb_model_file(model), eb_flags(list(strict = strict))), allow_status = TRUE))[[1]]
  list(ok = raw$ok, diagnostics = eb_rbind(raw$diagnostics), parse_error = raw$parse_error$message,
       content_hash = raw$content_hash)
}

eb_template <- function(id, dir = tempdir(),
                        templates = getOption("eightball.templates", Sys.getenv("EIGHTBALL_TEMPLATES"))) {
  if (!nzchar(templates) || !dir.exists(templates)) {
    stop("templates directory not found: set options(eightball.templates = \"/path/to/8ball/templates\"), ",
         "the EIGHTBALL_TEMPLATES environment variable, or pass `templates`", call. = FALSE)
  }
  src <- file.path(templates, paste0(id, ".8ball.yaml"))
  if (!file.exists(src)) {
    ids <- sub("\\.8ball\\.yaml$", "", list.files(templates, pattern = "\\.8ball\\.yaml$"))
    stop("unknown template '", id, "'; available: ", paste(ids, collapse = ", "), call. = FALSE)
  }
  dir.create(dir, showWarnings = FALSE, recursive = TRUE)
  dest <- file.path(dir, basename(src))
  file.copy(src, dest, overwrite = TRUE)
  # As MCP get_template: models that read data/ get the data folder next to them.
  if (any(grepl("source: data/", readLines(src, warn = FALSE), fixed = TRUE))) {
    file.copy(file.path(templates, "data"), dir, recursive = TRUE, overwrite = TRUE)
  }
  normalizePath(dest)
}
