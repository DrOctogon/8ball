import assert from "node:assert/strict";
import { test } from "node:test";
import { forecastChoices, ident, relativeFrom, relativeTo, relocateSources, toModelValidation, unique, useForecast } from "./modelUse.ts";

test("ident makes a valid model identifier", () => {
  assert.equal(ident("Unit price"), "unit_price");
  assert.equal(ident("2024 sales"), "s_2024_sales");
  assert.equal(ident("a1"), "a_1");
  assert.equal(ident("!!!"), "series");
  assert.equal(unique("x", { x: 1, x_2: 1 }), "x_3");
});

test("relativeTo and relativeFrom go up with ../ and handle Windows paths", () => {
  assert.equal(relativeTo("/m/data/a.csv", "/m/model.8ball.yaml"), "data/a.csv");
  assert.equal(relativeTo("/d/a.csv", "/m/x/model.yaml"), "../../d/a.csv");
  assert.equal(relativeTo("C:\\m\\data\\a.csv", "C:\\m\\model.yaml"), "data/a.csv");
  assert.equal(relativeTo("/m/a.csv", null), "/m/a.csv");
  assert.equal(relativeTo("data/a.csv", "/m/model.yaml"), "data/a.csv");
  assert.equal(relativeFrom("/m", "/m/a.csv"), "a.csv");
});

test("relocateSources rewrites absolute and moved relative sources, leaving fetched ones", () => {
  const model = { data: { a: { source: "/m/data/a.csv" }, b: { source: "rel/b.csv" }, c: { source: "http://x", fetch: {} } } };
  const first = relocateSources(model, null, "/m/model.yaml");
  assert.equal(first.data.a.source, "data/a.csv");
  assert.equal(first.data.b.source, "rel/b.csv");
  assert.equal(model.data.a.source, "/m/data/a.csv");
  const moved = relocateSources(first, "/m/model.yaml", "/m/sub/copy.yaml");
  assert.equal(moved.data.a.source, "../data/a.csv");
  assert.equal(moved.data.b.source, "../rel/b.csv");
  assert.equal(relocateSources(first, "/m/model.yaml", "/m/other.yaml"), null);
});

test("useForecast writes sum, mean, last, one period and each period", () => {
  const m = {};
  assert.match(useForecast(m, "fc", "sum", 6, "units", "u"), /u_total/);
  useForecast(m, "fc", "mean", 6, "units", "u");
  useForecast(m, "fc", "last", 6, "units", "u");
  useForecast(m, "fc", "period:3", 6, "units", "u");
  assert.deepEqual(m.assumptions.u_total.from_forecast, { forecast: "fc", aggregate: "sum" });
  assert.deepEqual(m.assumptions.u_average.from_forecast, { forecast: "fc", aggregate: "mean" });
  assert.deepEqual(m.assumptions.u_last.from_forecast, { forecast: "fc", aggregate: "last" });
  assert.deepEqual(m.assumptions.u_p3.from_forecast, { forecast: "fc", aggregate: "period", period: 3 });
  useForecast(m, "fc", "each", 3, "units", "e");
  assert.deepEqual(Object.keys(m.assumptions).filter((k) => k.startsWith("e_")), ["e_p1", "e_p2", "e_p3"]);
  assert.equal(m.assumptions.e_p2.from_forecast.period, 2);
  assert.equal(forecastChoices(4).filter((c) => c.key.startsWith("period:")).length, 4);
});

test("toModelValidation converts the analysis's request format to the model format", () => {
  assert.equal(toModelValidation({ kind: "in_sample" }), undefined);
  assert.deepEqual(toModelValidation({ kind: "holdout", size: 12 }), { kind: "holdout", size: 12 });
  assert.deepEqual(toModelValidation({ kind: "rolling_windows", size: { backtest_length: 24, stride: 3 } }), { kind: "rolling_windows", size: 24, stride: 3 });
  assert.deepEqual(toModelValidation({ kind: "rolling_windows", size: { backtest_length: 24, stride: 1 } }), { kind: "rolling_windows", size: 24 });
});
