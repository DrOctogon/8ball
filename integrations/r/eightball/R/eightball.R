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

# A data file path is used as is; a data frame or numeric vector is written to a temporary CSV.
eb_data_file <- function(data) {
  if (is.character(data) && length(data) == 1L) return(data)
  file <- tempfile("data-", fileext = ".csv")
  utils::write.csv(if (is.data.frame(data)) data else data.frame(value = as.numeric(data)), file, row.names = FALSE)
  file
}

# A list (e.g. steps, a reconciliation request) is written to a temporary JSON file; a path is used as is.
eb_json_file <- function(x) {
  if (is.character(x) && length(x) == 1L) return(x)
  file <- tempfile("request-", fileext = ".json")
  jsonlite::write_json(x, file, auto_unbox = TRUE, digits = NA, null = "null")
  file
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
    # `data refresh` answers {"ok": false, "error": ...} on stdout.
    json_error <- tryCatch(jsonlite::fromJSON(stdout, simplifyVector = FALSE)$error, error = function(e) NULL)
    if (!nzchar(msg) && is.character(json_error)) msg <- json_error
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
       text = eb_text_frame(raw$outputs),
       receipt = raw$receipt, warnings = unlist(raw$warnings), raw = raw, json = text)
}

# Text outputs' category frequencies: one row per output and category (most frequent first).
eb_text_frame <- function(items) {
  eb_rbind(unlist(lapply(items, function(o) {
    lapply(o$text$categories, function(c) list(name = o$name, value = c$value, count = c$count, share = c$share))
  }), recursive = FALSE))
}

eb_report <- function(model, file, trials = NULL, seed = NULL, scenario = NULL) {
  # The extension picks the format: .pdf, .xlsx, else HTML.
  flag <- switch(tolower(sub(".*\\.", "", basename(file))), pdf = "pdf", xlsx = "xlsx", "output")
  eb_exec(c("report", eb_model_file(model),
            eb_flags(c(stats::setNames(list(file), flag), list(trials = trials, seed = seed, scenario = scenario)))))
  invisible(normalizePath(file))
}

# One row per output, statistic and run of an e25 comparison (`compare`, `scenarios`); `column`
# names the run column.
eb_comparison_frame <- function(cmp, column) {
  runs <- vapply(cmp$runs, function(r) r$label, "")
  eb_rbind(unlist(lapply(cmp$outputs, function(o) {
    unlist(lapply(o$stats, function(s) {
      if (all(vapply(s$values, is.null, TRUE))) return(list())
      lapply(seq_along(runs), function(i) c(
        list(output = o$output, stat = s$stat), stats::setNames(list(runs[[i]]), column),
        list(value = na_if_null(s$values[[i]]), delta = na_if_null(s$deltas[[i]]),
             std_error = na_if_null(s$delta_std_errors[[i]]), beyond_error = na_if_null(s$beyond_error[[i]]))))
    }), recursive = FALSE)
  }), recursive = FALSE))
}

eb_scenarios <- function(model, trials = NULL, seed = NULL, sampling = NULL, decisions = NULL,
                         pdf = NULL, xlsx = NULL) {
  if (length(decisions)) decisions <- paste0(names(decisions), "=", decisions)
  text <- eb_exec(c("scenarios", eb_model_file(model),
                    eb_flags(list(trials = trials, seed = seed, sampling = sampling, decision = decisions,
                                  pdf = pdf, xlsx = xlsx))))
  raw <- eb_json(text)
  comparison <- eb_comparison_frame(raw$comparison, "scenario")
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
  file <- eb_data_file(data)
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

# Turn the named list fields of a parsed result into data frames (when present).
eb_frames <- function(raw, fields) {
  for (f in intersect(fields, names(raw))) raw[[f]] <- eb_rbind(raw[[f]])
  raw
}

# The `columns` and `rows` of `data prepare` / `data preview` as a data frame.
eb_table_frame <- function(raw) {
  cols <- unlist(raw$columns)
  out <- lapply(seq_along(cols), function(j) unlist(lapply(raw$rows, function(r) na_if_null(r[[j]]))))
  out <- lapply(out, function(v) if (is.null(v)) character() else v)
  df <- as.data.frame(stats::setNames(out, cols), stringsAsFactors = FALSE, optional = TRUE)
  attr(df, "total_rows") <- raw$total_rows
  attr(df, "steps") <- eb_rbind(raw$steps)
  df
}

eb_schema <- function() eb_json(eb_exec("schema"))

eb_tornado <- function(model, percentiles = NULL) {
  raw <- eb_json(eb_exec(c("tornado", eb_model_file(model),
                           eb_flags(list(percentiles = if (length(percentiles)) paste(percentiles, collapse = ","))))))
  bars <- eb_rbind(unlist(lapply(raw$outputs, function(o) lapply(o$bars, function(b) {
    at <- stats::setNames(lapply(b$points, function(p) na_if_null(p$output)),
                          vapply(b$points, function(p) paste0("p", round(p$percentile * 100, 4)), ""))
    c(list(output = o$output, base = na_if_null(o$base), assumption = b$assumption, swing = na_if_null(b$swing)), at)
  })), recursive = FALSE))
  list(bars = bars, raw = raw)
}

eb_sensitivity <- function(model, samples = NULL, seed = NULL) {
  raw <- eb_json(eb_exec(c("sensitivity", eb_model_file(model), eb_flags(list(samples = samples, seed = seed)))))
  indices <- eb_rbind(unlist(lapply(raw$outputs, function(o) lapply(o$indices, function(i) {
    c(list(output = o$output), i)
  })), recursive = FALSE))
  list(indices = indices, raw = raw)
}

eb_frontier <- function(model, points = NULL, max_candidates = NULL, trials = NULL, islands = NULL, seed = NULL, ...) {
  raw <- eb_json(eb_exec(c("frontier", eb_model_file(model),
                           eb_flags(c(list(points = points, max_candidates = max_candidates, trials = trials,
                                           islands = islands, seed = seed), list(...))))))
  frame <- eb_rbind(lapply(raw$points, function(p) {
    obj <- stats::setNames(lapply(p$objectives, na_if_null), paste0("objective_", seq_along(p$objectives)))
    c(p$decisions, obj, list(bound = na_if_null(p$bound), feasible = p$feasible))
  }))
  list(points = frame, objectives = raw$objectives, raw = raw)
}

eb_decision_table <- function(model, vars, output, stat = NULL, points = NULL, trials = NULL, seed = NULL, ...) {
  raw <- eb_json(eb_exec(c("decision-table", eb_model_file(model),
                           eb_flags(c(list(vars = paste(vars, collapse = ","), output = output, stat = stat,
                                           points = points, trials = trials, seed = seed), list(...))))))
  names <- unlist(raw$variables)
  first <- unlist(raw$values[[1]])
  second <- if (length(names) > 1L) unlist(raw$values[[2]]) else NA
  cells <- eb_rbind(unlist(lapply(seq_along(first), function(i) lapply(seq_along(second), function(j) {
    c(stats::setNames(as.list(c(first[[i]], second[[j]])[seq_along(names)]), names),
      list(value = na_if_null(raw$cells[[i]][[j]])))
  })), recursive = FALSE))
  list(table = cells, best = raw$best, best_value = raw$best_value, raw = raw)
}

eb_sim2d <- function(model, uncertain, outer = NULL, inner = NULL, seed = NULL) {
  raw <- eb_json(eb_exec(c("sim2d", eb_model_file(model),
                           eb_flags(list(uncertain = paste(uncertain, collapse = ","), outer = outer,
                                         inner = inner, seed = seed)))))
  outputs <- eb_rbind(lapply(raw$outputs, function(o) {
    list(output = o$output, mean_p05 = o$mean$p05, mean_p50 = o$mean$p50, mean_p95 = o$mean$p95)
  }))
  list(outputs = outputs, raw = raw)
}

eb_discover <- function(model, output, below = NULL, above = NULL, min_coverage = NULL, trials = NULL, seed = NULL) {
  raw <- eb_json(eb_exec(c("discover", eb_model_file(model),
                           eb_flags(list(output = output, below = below, above = above, min_coverage = min_coverage,
                                         trials = trials, seed = seed)))))
  trajectory <- eb_rbind(lapply(raw$trajectory, function(b) {
    list(coverage = b$coverage, density = b$density, support = b$support, restricted = length(b$limits))
  }))
  # The CLI reports a 0-based box index.
  suggested <- if (!is.null(raw$suggested)) eb_rbind(raw$trajectory[[raw$suggested + 1L]]$limits)
  list(trajectory = trajectory, suggested = suggested, base_rate = raw$base_rate, raw = raw)
}

eb_bootstrap <- function(model, output, method = NULL, samples = NULL, confidence = NULL, trials = NULL, seed = NULL) {
  raw <- eb_json(eb_exec(c("bootstrap", eb_model_file(model),
                           eb_flags(list(output = output, method = method, samples = samples,
                                         confidence = confidence, trials = trials, seed = seed)))))
  list(stats = eb_rbind(raw$stats), raw = raw)
}

eb_voi <- function(model, output, minimize = FALSE, levels = NULL, trials = NULL, seed = NULL) {
  raw <- eb_json(eb_exec(c("voi", eb_model_file(model),
                           eb_flags(list(output = output, minimize = minimize, levels = levels,
                                         trials = trials, seed = seed)))))
  alternatives <- eb_rbind(lapply(raw$alternatives, function(a) c(a$decisions, list(expected = a$expected))))
  list(evpi = raw$evpi, evppi = eb_rbind(raw$evppi), alternatives = alternatives, raw = raw)
}

eb_tree <- function(model, trials = NULL, seed = NULL) {
  raw <- eb_json(eb_exec(c("tree", eb_model_file(model), eb_flags(list(trials = trials, seed = seed)))))
  nodes <- eb_rbind(lapply(raw$nodes, function(n) n[intersect(names(n), c("name", "type", "value", "probability",
                                                                          "optimal_path", "best"))]))
  list(value = raw$value, policy = eb_rbind(raw$policy), nodes = nodes, evpi = raw$evpi$overall, raw = raw)
}

# One row per series and period of a reconciliation result.
eb_reconciled_frame <- function(rec) {
  eb_rbind(unlist(lapply(rec$series, function(s) lapply(seq_along(rec$labels), function(k) {
    list(id = s$id, label = rec$labels[[k]], forecast = na_if_null(s$forecast[[k]]),
         lower = na_if_null(s$lower[[k]]), upper = na_if_null(s$upper[[k]]))
  })), recursive = FALSE))
}

eb_reconcile <- function(request, method = NULL, level = NULL, non_negative = FALSE) {
  raw <- eb_json(eb_exec(c("reconcile", eb_json_file(request),
                           eb_flags(list(method = method, level = level, non_negative = non_negative)))))
  list(forecasts = eb_reconciled_frame(raw), method = raw$method, notes = unlist(raw$notes), raw = raw)
}

eb_forecast_hierarchy <- function(data, hierarchy, id, horizon = NULL, ...) {
  if (is.data.frame(hierarchy)) hierarchy <- eb_data_file(hierarchy)
  raw <- eb_json(eb_exec(c("forecast-hierarchy", eb_data_file(data),
                           eb_flags(c(list(hierarchy = hierarchy, id = id, horizon = horizon), list(...))))))
  nodes <- eb_rbind(lapply(raw$nodes, function(n) list(id = n$id, leaves = n$leaves, method = na_if_null(n$method))))
  list(forecasts = eb_reconciled_frame(raw$reconciliation), nodes = nodes, raw = raw)
}

eb_classify <- function(data, id, value = NULL, time = NULL, sheet = NULL, a = NULL, b = NULL, x = NULL, y = NULL) {
  raw <- eb_json(eb_exec(c("classify", eb_data_file(data),
                           eb_flags(list(id = id, value = value, time = time, sheet = sheet, a = a, b = b, x = x, y = y)))))
  out <- eb_rbind(lapply(raw, function(i) {
    c(i[setdiff(names(i), "demand")],
      list(demand = i$demand$class, adi = na_if_null(i$demand$adi), cv2 = na_if_null(i$demand$cv2)))
  }))
  attr(out, "raw") <- raw
  out
}

eb_fit <- function(data, column = NULL, families = NULL, rank = NULL, top = NULL) {
  raw <- eb_json(eb_exec(c("fit", eb_data_file(data),
                           eb_flags(list(column = column, families = if (length(families)) paste(families, collapse = ","),
                                         rank = rank, top = top)))))
  fits <- eb_rbind(lapply(raw$fits, function(f) {
    # `dist` is JSON, which is also YAML: paste it into an assumption.
    c(list(family = f$dist$type, dist = as.character(jsonlite::toJSON(f$dist, auto_unbox = TRUE, digits = NA))),
      f[setdiff(names(f), "dist")])
  }))
  list(fits = fits, column = raw$column, n = raw$n, raw = raw)
}

eb_test <- function(data, kind, value, group = NULL, value2 = NULL, ...) {
  raw <- eb_json(eb_exec(c("test", eb_data_file(data),
                           eb_flags(c(list(kind = kind, value = value, group = group, value2 = value2), list(...))))))
  eb_frames(raw, c("samples", "pairwise", "checks"))
}

eb_regress <- function(data, y, x, logistic = FALSE, reference = NULL, sheet = NULL) {
  if (length(reference)) reference <- paste0(names(reference), "=", reference)
  raw <- eb_json(eb_exec(c("regress", eb_data_file(data),
                           eb_flags(list(y = y, x = paste(x, collapse = ","), logistic = logistic,
                                         reference = reference, sheet = sheet)))))
  eb_frames(raw, c("coefficients", "checks"))
}

eb_estimate_elasticity <- function(data, units, price, promotion = NULL, depth = NULL, ...) {
  raw <- eb_json(eb_exec(c("estimate", "elasticity", eb_data_file(data),
                           eb_flags(c(list(units = units, price = price, promotion = promotion, depth = depth),
                                      list(...))))))
  raw$regression <- eb_frames(raw$regression, c("coefficients", "checks"))
  raw
}

eb_estimate_lift <- function(data, units, promotion, dip_periods = NULL, ...) {
  raw <- eb_json(eb_exec(c("estimate", "lift", eb_data_file(data),
                           eb_flags(c(list(units = units, promotion = promotion, dip_periods = dip_periods),
                                      list(...))))))
  raw$baseline <- eb_frames(raw$baseline, c("coefficients", "checks"))
  eb_frames(raw, "promotions")
}

eb_fetch <- function(source, ..., out = NULL) {
  args <- list(...)
  named <- if (is.null(names(args))) rep(FALSE, length(args)) else nzchar(names(args))
  # Global options (--out) go before the source; unnamed arguments are its positional ones.
  text <- eb_exec(c("fetch", eb_flags(list(out = out)), source, as.character(unlist(args[!named])),
                    eb_flags(args[named])))
  if (!is.null(out)) return(invisible(normalizePath(out)))
  eb_json(text)
}

eb_data_refresh <- function(model, names = NULL) {
  raw <- eb_json(eb_exec(c("data", "refresh", eb_model_file(model), as.character(names))))
  eb_rbind(lapply(raw$refreshed, function(r) list(name = r$name, values = na_if_null(r$values),
                                                  fetched_at = na_if_null(r$meta$fetched_at),
                                                  attribution = na_if_null(r$meta$attribution))))
}

eb_data_sources <- function() {
  raw <- eb_json(eb_exec(c("data", "sources")))
  eb_rbind(lapply(raw$sources, function(s) s[setdiff(names(s), "example")]))
}

eb_data_resample <- function(data, to, how, time = NULL, value = NULL, sheet = NULL, week_end = NULL) {
  raw <- eb_json(eb_exec(c("data", "resample", eb_data_file(data),
                           eb_flags(list(to = to, how = how, time = time, value = value, sheet = sheet,
                                         week_end = week_end)))))
  out <- data.frame(unlist(raw$labels), unlist(lapply(raw$values, na_if_null)), stringsAsFactors = FALSE)
  names(out) <- c(if (is.null(raw$time)) "date" else raw$time, raw$name)
  attr(out, "frequency") <- raw$frequency
  out
}

eb_data_prepare <- function(data, steps, sheet = NULL) {
  eb_table_frame(eb_json(eb_exec(c("data", "prepare", eb_data_file(data),
                                   eb_flags(list(steps = eb_json_file(steps), sheet = sheet))))))
}

eb_data_preview <- function(model, entry, rows = NULL) {
  eb_table_frame(eb_json(eb_exec(c("data", "preview", eb_model_file(model), entry, eb_flags(list(rows = rows))))))
}

eb_import_excel <- function(workbook, out = NULL, outputs = NULL, sheet = NULL, uncertain = NULL, mark = NULL,
                            iterate = FALSE, ref_as_missing = FALSE, force = FALSE) {
  raw <- eb_json(eb_exec(c("import-excel", workbook,
                           eb_flags(list(out = out, output = outputs, sheet = sheet, uncertain = uncertain,
                                         mark = mark, iterate = iterate, ref_as_missing = ref_as_missing,
                                         force = force)))))
  list(model = raw$model_path, report_path = raw$report_path, summary = unlist(raw$report$summary),
       cells = eb_rbind(raw$report$cells), raw = raw)
}

eb_compare <- function(runs, model = NULL) {
  # eb_run() results are written to temporary files; paths and history entries are used as is.
  files <- vapply(runs, function(r) {
    if (is.list(r) && !is.null(r$json)) {
      f <- tempfile("run-", fileext = ".json")
      writeLines(r$json, f, useBytes = TRUE)
      f
    } else {
      as.character(r)
    }
  }, "")
  raw <- eb_json(eb_exec(c("compare", files, eb_flags(list(model = model)))))
  list(comparison = eb_comparison_frame(raw, "run"), runs = eb_rbind(raw$runs), raw = raw)
}

eb_replay <- function(receipt, model) {
  raw <- eb_json(eb_exec(c("replay", receipt, eb_flags(list(model = model))), allow_status = TRUE))
  list(identical = raw$identical, model_matches = raw$model_matches, same_platform = raw$same_platform, raw = raw)
}
