test_that("a missing binary gives a clear error", {
  old <- options(eightball.bin = file.path(tempdir(), "no-such-8ball"))
  on.exit(options(old))
  expect_error(eb_run("x.8ball.yaml"), "8ball binary not found.*eightball.bin.*EIGHTBALL_BIN")
})

test_that("CLI flags are built from named arguments", {
  expect_equal(eightball:::eb_flags(list(max_candidates = 5, log = TRUE, seed = NULL, all = FALSE,
                                         regressor = c("a", "b:1"))),
               c("--max-candidates", "5", "--log", "--regressor", "a", "--regressor", "b:1"))
})

test_that("futura-apartments runs end to end with ~90% certainty of profit", {
  skip_if_no_8ball()
  skip_if_no_templates()
  model <- eb_template("futura-apartments", file.path(tempdir(), "my models"), templates = templates_dir())
  expect_true(file.exists(model))
  expect_true(eb_validate(model)$ok)

  r <- eb_run(model, trials = 20000, seed = 42)
  expect_equal(r$receipt$seed, 42)
  expect_equal(r$receipt$trials_run, 20000)
  profit <- r$outputs[r$outputs$name == "profit", ]
  expect_equal(nrow(profit), 1)
  expect_equal(profit$certainty, 0.9, tolerance = 0.02)
  expect_equal(profit$mean, 2500, tolerance = 0.05)
  expect_true(profit$p5 < profit$p50 && profit$p50 < profit$p95)
  expect_setequal(r$assumptions$name, c("units_rented", "operating_costs"))

  # A fixed seed reproduces the statistics exactly; YAML text works like a file.
  again <- eb_run(paste(readLines(model), collapse = "\n"), trials = 20000, seed = 42)
  expect_identical(again$outputs$mean, r$outputs$mean)

  html <- file.path(tempdir(), "futura report.html")
  expect_equal(eb_report(model, html, trials = 500, seed = 1), normalizePath(html))
  expect_true(file.size(html) > 1000)
})

test_that("text outputs report category frequencies", {
  skip_if_no_8ball()
  m <- paste0("schema: 8ball/v0\nname: t\nassumptions:\n  x: { dist: { type: uniform, min: 0, max: 1 } }\n",
              "formulas:\n  band: IF(x < 0.5, \"low\", \"high\")\noutputs:\n  band: {}\n")
  r <- eb_run(m, trials = 2000, seed = 7)
  expect_setequal(r$text$value, c("low", "high"))
  expect_equal(sum(r$text$count), 2000)
  expect_true(all(r$text$name == "band"))
  expect_true(is.null(r$outputs$mean) || is.na(r$outputs$mean[r$outputs$name == "band"]))
})

test_that("CLI errors are surfaced", {
  skip_if_no_8ball()
  bad <- "schema: 8ball/v0\nname: bad\nformulas:\n  y: zz\noutputs:\n  y: {}\n"
  v <- eb_validate(bad)
  expect_false(v$ok)
  expect_match(v$diagnostics$message[1], "unknown name 'zz'")
  expect_error(eb_run(bad), "8ball run failed.*unknown name 'zz'")
  expect_error(eb_run(file.path(tempdir(), "missing.8ball.yaml")), "model file not found")
})

test_that("optimize returns candidates and the best one", {
  skip_if_no_8ball()
  skip_if_no_templates()
  o <- eb_optimize(eb_template("inventory-order", templates = templates_dir()), max_candidates = 20,
                   trials = 200, seed = 1)
  expect_true(all(c("id", "order_qty", "objective_1", "feasible") %in% names(o$candidates)))
  expect_equal(nrow(o$best), 1)
  expect_true(o$best$feasible)
  expect_true(o$best$id %in% o$candidates$id)
})

test_that("forecast returns a data frame for a vector, a file and a panel", {
  skip_if_no_8ball()
  f <- eb_forecast(c(112, 118, 132, 129, 121, 135, 148, 148, 136, 119, 104, 118), horizon = 3)
  expect_equal(nrow(f), 3)
  expect_named(f, c("series", "label", "method", "forecast", "lower", "upper"))
  expect_true(all(f$lower <= f$forecast & f$forecast <= f$upper))

  skip_if_no_templates()
  p <- eb_forecast(file.path(templates_dir(), "data", "store-sales.csv"), horizon = 2, id = "store")
  expect_equal(nrow(p), 2 * length(unique(p$series)))
  expect_gt(length(unique(p$series)), 1)
})

test_that("forecast with regression_arima returns the regressor coefficients in the raw result", {
  skip_if_no_8ball()
  set.seed(7)
  n <- 72
  price <- 10 + 6 * runif(n)
  u <- as.numeric(stats::filter(8 * (runif(n) - 0.5), 0.7, method = "recursive"))
  d <- data.frame(month = format(seq(as.Date("2019-01-01"), by = "month", length.out = n)),
                  sales = 300 - 8 * price + u, price = price)
  f <- eb_forecast(d, horizon = 3, value = "sales", regressor = "price", methods = "regression_arima")
  expect_equal(nrow(f), 3)
  expect_equal(f$method[1], "regression_arima")
  coef <- attr(f, "raw")$forecast$regression_arima$coefficients[[1]]
  expect_equal(coef$term, "price")
  expect_gt(coef$std_error, 0)
  expect_lt(abs(coef$value + 8), 1)
})

test_that("templates that read data are copied with their data folder", {
  skip_if_no_templates()
  model <- eb_template("toledo-gas", file.path(tempdir(), "toledo"), templates = templates_dir())
  expect_true(file.exists(file.path(dirname(model), "data", "toledo-gas.csv")))
  expect_error(eb_template("nope", templates = templates_dir()), "unknown template 'nope'; available: .*futura-apartments")
  expect_error(eb_template("futura-apartments", templates = ""), "templates directory not found")
})

test_that("scenarios run with common random numbers and compare with the base", {
  skip_if_no_8ball()
  skip_if_no_templates()
  model <- eb_template("saas-dcf-scenarios", templates = templates_dir())
  pdf <- file.path(tempdir(), "scenarios.pdf")
  s <- eb_scenarios(model, trials = 2000, seed = 4, pdf = pdf)
  expect_true(file.size(pdf) > 1000)
  expect_equal(s$seed, 4)
  expect_equal(s$scenarios$name, c("base", "bear", "bull", "higher_discount_rate"))
  expect_equal(s$scenarios$overrides[4], "input discount_rate: 0.1 → 0.12")
  mean <- subset(s$comparison, output == "enterprise_value" & stat == "mean")
  expect_equal(mean$scenario, s$scenarios$name)
  expect_equal(mean$beyond_error, c(NA, TRUE, TRUE, TRUE))
  # A scenario equals its own run with the same seed.
  bear <- eb_run(model, trials = 2000, seed = 4, scenario = "bear")
  expect_identical(bear$outputs$mean[bear$outputs$name == "enterprise_value"], mean$value[2])
  expect_equal(bear$receipt$scenario, "bear")
  expect_error(eb_run(model, scenario = "nope"), "unknown scenario 'nope'")
})

test_that("diff lists model changes in sentences", {
  skip_if_no_8ball()
  skip_if_no_templates()
  d <- eb_diff(file.path(templates_dir(), "saas-dcf.8ball.yaml"),
               file.path(templates_dir(), "saas-dcf-scenarios.8ball.yaml"))
  expect_equal(unname(attr(d, "counts")[c("added", "removed", "changed")]), c(3, 0, 3))
  expect_true("New scenario bear (2 overrides)" %in% d$summary)
  expect_true(all(d$section[d$kind == "added"] == "scenarios"))
})
