# The wrappers added for surface parity (e31s02): one test per CLI command they drive.

data_file <- function(...) file.path(templates_dir(), "data", ...)

test_that("report writes PDF and Excel by extension", {
  skip_if_no_8ball()
  skip_if_no_templates()
  model <- file.path(templates_dir(), "futura-apartments.8ball.yaml")
  pdf <- file.path(tempdir(), "futura.pdf")
  xlsx <- file.path(tempdir(), "futura.xlsx")
  expect_equal(eb_report(model, pdf, trials = 300, seed = 1), normalizePath(pdf))
  expect_identical(readBin(pdf, "raw", 5), charToRaw("%PDF-"))
  eb_report(model, xlsx, trials = 300, seed = 1)
  expect_identical(readBin(xlsx, "raw", 2), charToRaw("PK"))
})

test_that("schema is the model JSON Schema", {
  skip_if_no_8ball()
  s <- eb_schema()
  expect_true(all(c("settings", "assumptions", "scenarios") %in% names(s$properties)))
})

test_that("tornado and Sobol sensitivity rank the assumptions", {
  skip_if_no_8ball()
  skip_if_no_templates()
  model <- file.path(templates_dir(), "futura-apartments.8ball.yaml")
  t <- eb_tornado(model)
  expect_setequal(t$bars$assumption, c("units_rented", "operating_costs"))
  expect_true(all(c("output", "base", "swing", "p10", "p90") %in% names(t$bars)))
  expect_equal(t$bars$swing[t$bars$assumption == "units_rented"], 4000)
  s <- eb_sensitivity(model, samples = 256, seed = 1)
  expect_named(s$indices, c("output", "assumption", "first_order", "total"))
  expect_equal(s$indices$assumption[which.max(s$indices$total)], "units_rented")
})

test_that("frontier, decision table, 2D simulation and value of information", {
  skip_if_no_8ball()
  skip_if_no_templates()
  f <- eb_frontier(file.path(templates_dir(), "cvar-allocation.8ball.yaml"), points = 3, max_candidates = 10,
                   trials = 200, seed = 1)
  expect_true(all(c("risky_share", "objective_1", "objective_2", "feasible") %in% names(f$points)))
  expect_gte(nrow(f$points), 2)
  inventory <- file.path(templates_dir(), "inventory-order.8ball.yaml")
  d <- eb_decision_table(inventory, "order_qty", "profit", points = 3, trials = 500, seed = 1)
  expect_named(d$table, c("order_qty", "value"))
  expect_equal(nrow(d$table), 3)
  expect_equal(max(d$table$value), d$best_value)
  s <- eb_sim2d(inventory, "demand", outer = 3, inner = 50, seed = 1)
  expect_true("profit" %in% s$outputs$output)
  expect_true(all(s$outputs$mean_p05 <= s$outputs$mean_p95))
  v <- eb_voi(inventory, "profit", levels = 3, trials = 500, seed = 1)
  expect_gt(v$evpi, 0)
  expect_equal(v$evppi$assumption[1], "demand")
  expect_true("expected" %in% names(v$alternatives))
})

test_that("scenario discovery and bootstrap", {
  skip_if_no_8ball()
  skip_if_no_templates()
  d <- eb_discover(file.path(templates_dir(), "inventory-order.8ball.yaml"), "profit", below = 20000,
                   trials = 2000, seed = 1)
  expect_equal(d$trajectory$coverage[1], 1)
  expect_equal(d$suggested$assumption[1], "demand")
  b <- eb_bootstrap(file.path(templates_dir(), "futura-apartments.8ball.yaml"), "profit", samples = 50,
                    trials = 1000, seed = 1)
  mean <- b$stats[b$stats$stat == "mean", ]
  expect_true(mean$lower < mean$estimate && mean$estimate < mean$upper)
})

test_that("decision tree rolls back to the optimal policy", {
  skip_if_no_8ball()
  skip_if_no_templates()
  t <- eb_tree(file.path(templates_dir(), "product-launch-decision-tree.8ball.yaml"))
  expect_equal(t$value, 352.5, tolerance = 1e-9)
  expect_equal(t$policy$option, c("test market first", "launch", "license"))
  expect_gt(t$evpi, 0)
  expect_true("plan" %in% t$nodes$name)
})

test_that("reconciliation and hierarchical forecasts", {
  skip_if_no_8ball()
  skip_if_no_templates()
  r <- eb_reconcile(file.path(templates_dir(), "reconcile-shops.json"))
  expect_equal(r$method, "bottom_up")
  expect_named(r$forecasts, c("id", "label", "forecast", "lower", "upper"))
  # Bottom-up: a parent is the sum of its children.
  request <- jsonlite::fromJSON(file.path(templates_dir(), "reconcile-shops.json"), simplifyVector = FALSE)
  again <- eb_reconcile(request, method = "bottom_up")
  expect_identical(again$forecasts, r$forecasts)
  h <- eb_forecast_hierarchy(data_file("shop-sales.csv"), file.path(templates_dir(), "shop-hierarchy.csv"),
                             id = "store", horizon = 2, methods = "single_exponential_smoothing", paths = 50,
                             seed = 1)
  expect_equal(nrow(h$forecasts), 2 * nrow(h$nodes))
  expect_true(all(h$forecasts$lower <= h$forecasts$upper))
})

test_that("classify, fit, test and regress take files and data frames", {
  skip_if_no_8ball()
  skip_if_no_templates()
  cls <- eb_classify(data_file("store-sales.csv"), id = "store")
  expect_equal(nrow(cls), 6)
  expect_true(all(cls$abc %in% c("A", "B", "C")) && all(c("xyz", "demand") %in% names(cls)))
  f <- eb_fit(data_file("spare-parts.csv"), top = 3)
  expect_equal(f$column, "demand")
  expect_true(nrow(f$fits) >= 1 && all(nzchar(f$fits$family)))
  expect_equal(jsonlite::fromJSON(f$fits$dist[1])$type, f$fits$family[1])
  x <- eb_fit(c(1.2, 3.4, 2.2, 5.1, 4.4, 2.9, 3.3, 3.8), families = "normal")
  expect_equal(x$fits$family, "normal")

  plants <- data.frame(plant = rep(c("a", "b", "c"), each = 4),
                       yield = c(10.1, 9.6, 10.8, 9.9, 12.9, 13.4, 12.2, 13.1, 10.9, 11.3, 10.2, 11.0),
                       dose = rep(1:4, 3))
  t <- eb_test(plants, "tukey", "yield", group = "plant")
  expect_equal(paste(t$pairwise$a, t$pairwise$b), c("a b", "a c", "b c"))
  expect_true(t$p_value < 0.05)
  r <- eb_regress(plants, "yield", c("dose", "plant"), reference = c(plant = "c"))
  expect_equal(r$coefficients$term, c("Intercept", "dose", "plant[T.a]", "plant[T.b]"))
  expect_equal(r$n, 12)
})

test_that("price elasticity and promotion lift", {
  skip_if_no_8ball()
  skip_if_no_templates()
  e <- eb_estimate_elasticity(data_file("beauty-mascara-weekly-sales.csv"), "units", "price",
                              promotion = "promotion")
  expect_equal(e$elasticity$term, "log_price")
  expect_true(e$elasticity$ci_low < e$elasticity$estimate && e$elasticity$estimate < e$elasticity$ci_high)
  expect_true("log_price" %in% e$regression$coefficients$term)
  l <- eb_estimate_lift(data_file("beauty-serum-weekly-sales.csv"), "units", "promotion")
  expect_equal(nrow(l$promotions), 11)
  expect_gt(l$average_lift$estimate, 0)
})

test_that("data sources, resample, prepare and preview", {
  skip_if_no_8ball()
  skip_if_no_templates()
  s <- eb_data_sources()
  expect_true(all(c("fred", "world_bank") %in% s$name))
  expect_true(all(c("publisher", "key", "licence") %in% names(s)))
  m <- eb_data_resample(data_file("daily-shop-sales.csv"), "monthly", "sum")
  expect_named(m, c("date", "units"))
  expect_equal(m$units[1], 11955)
  expect_equal(attr(m, "frequency"), "monthly")
  p <- eb_data_prepare(data_file("beauty-serum-weekly-sales.csv"), list(list(filter = list(expr = "units > 2000"))))
  expect_equal(nrow(p), 143)
  expect_true(all(p$units > 2000))
  expect_equal(attr(p, "steps")$rows_in, 156)
  v <- eb_data_preview(file.path(templates_dir(), "toledo-gas.8ball.yaml"), "usage", rows = 2)
  expect_equal(nrow(v), 2)
  expect_equal(attr(v, "total_rows"), 72)
  expect_equal(names(v)[1], "month")
})

test_that("refresh without fetch entries and fetch errors are reported", {
  skip_if_no_8ball()
  skip_if_no_templates()
  expect_equal(nrow(eb_data_refresh(file.path(templates_dir(), "futura-apartments.8ball.yaml"))), 0)
  expect_error(eb_data_refresh(file.path(templates_dir(), "cpi-indexed-contract.8ball.yaml"), "nope"),
               "unknown data entry 'nope'")
  # Port 9 (discard) refuses the connection: no network is used.
  expect_error(eb_fetch("url", url = "http://127.0.0.1:9/x.csv", time = "a", value = "b",
                        out = file.path(tempdir(), "x.csv")),
               "8ball fetch failed.*127.0.0.1:9")
})

test_that("import-excel writes a model that runs", {
  skip_if_no_8ball()
  skip_if_no_templates()
  workbook <- file.path(dirname(templates_dir()), "crates", "eightball-excel", "tests", "fixtures", "arithmetic.xlsx")
  out <- file.path(tempdir(), "imported", "arithmetic.8ball.yaml")
  dir.create(dirname(out), showWarnings = FALSE)
  i <- eb_import_excel(workbook, out = out, force = TRUE)
  expect_equal(normalizePath(i$model), normalizePath(out))
  expect_equal(unname(i$summary["refused"]), 0)
  expect_true(eb_validate(out)$ok)
})

test_that("compare and replay saved runs", {
  skip_if_no_8ball()
  skip_if_no_templates()
  model <- file.path(templates_dir(), "futura-apartments.8ball.yaml")
  dir <- file.path(tempdir(), "replay")
  a <- eb_run(model, trials = 500, seed = 1, out = dir)
  b <- eb_run(model, trials = 500, seed = 2)
  cmp <- eb_compare(list(a, b))
  mean <- subset(cmp$comparison, output == "profit" & stat == "mean")
  expect_equal(mean$value, c(a$outputs$mean, b$outputs$mean))
  expect_true(is.na(mean$delta[1]) || mean$delta[1] == 0)
  expect_equal(nrow(cmp$runs), 2)
  r <- eb_replay(file.path(dir, "receipt.json"), model)
  expect_true(r$identical)
  other <- eb_replay(file.path(dir, "receipt.json"), file.path(templates_dir(), "saas-dcf.8ball.yaml"))
  expect_false(other$identical)
})
