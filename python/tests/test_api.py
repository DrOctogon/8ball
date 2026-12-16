"""Python API tests (run: python -m pytest python/tests after `maturin develop`)."""

import json
import math
import os
import sys
import zipfile
from pathlib import Path

import pytest

import eightball as eb


def test_template_run_and_statistics():
    m = eb.Model.from_template("futura-apartments")
    assert m.ok
    r = m.run(trials=20_000, seed=7)
    profit = r["profit"]
    assert 0.88 < profit.certainty < 0.93  # Crystal Ball tutorial: ~90% chance of profit
    assert profit.percentile(0.5) == pytest.approx(sorted(r.values("profit"))[10_000], rel=0.02)
    assert len(r.values("profit")) == 20_000
    assert math.isclose(sum(r.values("profit")) / 20_000, profit.mean, rel_tol=1e-9)
    with pytest.raises(KeyError):
        r["nope"]


def test_text_output_reports_category_frequencies():
    m = eb.Model.from_yaml(
        "schema: 8ball/v0\nname: t\nassumptions:\n  x: { dist: { type: uniform, min: 0, max: 1 } }\n"
        "formulas:\n  band: IF(x < 0.5, \"low\", \"high\")\n  y: x * 2\noutputs:\n  band: {}\n  y: {}\n"
    )
    r = m.run(trials=2_000, seed=7)
    band = r["band"]
    assert [c["value"] for c in band.categories] in (["high", "low"], ["low", "high"])
    assert sum(c["count"] for c in band.categories) == 2_000
    assert band.summary == {} and math.isnan(band.mean)
    assert "text, 2 categories" in repr(band)
    assert r["y"].categories == []


def test_build_validate_and_errors():
    m = eb.Model.from_dict({
        "schema": "8ball/v0", "name": "t",
        "assumptions": {"x": {"dist": {"type": "uniform", "min": 0, "max": 1}}},
        "formulas": {"y": "2 * x + z"},
        "outputs": {"y": {}},
    })
    assert not m.ok
    assert any("z" in d["message"] for d in m.validate())
    with pytest.raises(eb.ModelError, match="z"):
        m.run()


def test_optimize_sensitivity_report(tmp_path):
    m = eb.Model.from_template("inventory-order", write_to=str(tmp_path))
    best = m.optimize()["best"]
    assert best["feasible"]
    assert m.tornado()["outputs"][0]["bars"]
    out = m.report(tmp_path / "r.html", trials=500, seed=1)
    assert os.path.getsize(out) > 1000
    pdf = m.report(pdf=tmp_path / "r.pdf", trials=500, seed=1)
    assert pdf == str(tmp_path / "r.pdf")
    data = open(pdf, "rb").read()
    assert data.startswith(b"%PDF-") and b"/FontFile2" in data
    xlsx = m.report(xlsx=tmp_path / "r.xlsx", trials=500, seed=1)
    names = zipfile.ZipFile(xlsx).namelist()
    assert "xl/charts/chart1.xml" in names
    assert len([n for n in names if n.startswith("xl/worksheets/sheet")]) == 6


def test_forecast_values_and_files(tmp_path):
    air = [112, 118, 132, 129, 121, 135, 148, 148, 136, 119, 104, 118] * 4
    air = [v * (1 + 0.02 * i) for i, v in enumerate(air)]
    f = eb.forecast(air, horizon=6)
    assert len(f["forecast"]) == 6
    assert f["seasonal_period"] == 12
    eb.Model.from_template("airline-capacity", write_to=str(tmp_path))
    g = eb.forecast(tmp_path / "data" / "airline-passengers.csv", horizon=3, holdout=12)
    assert g["best"]["method"] == "Holt-Winters multiplicative"


def test_forecast_panel(tmp_path):
    data = tmp_path / "panel.csv"
    rows = ["store,month,sales", "short,2024-01-01,1"]
    for t in reversed(range(24)):
        for store, base in [("north", 100), ("south", 1000)]:
            rows.append(f"{store},{2023 + t // 12}-{1 + t % 12:02d}-01,{base + t}")
    data.write_text("\n".join(rows) + "\n")
    p = eb.forecast(data, id="store", horizon=3, holdout=4, measure="wape",
                    methods=["single_exponential_smoothing"])
    assert p["summary"]["series"] == 3
    assert p["summary"]["failed"] == 1
    assert p["summary"]["wins"] == [["Single exponential smoothing", 2]]
    assert p["summary"]["wape"] > 0
    short, north, south = p["series"]
    assert short["id"] == "short" and short["error"]
    assert north["id"] == "north" and south["id"] == "south"
    assert len(north["forecast"]) == 3
    assert north["forecast"][0]["period"] == "2025-01-01"
    assert north["best"]["validation"]["wape"] >= 0
    assert "paths" not in north and "history" not in north
    # The Python wrapper and generic MCP call have identical output.
    assert p == eb.call("forecast_data", file=data, id="store", horizon=3,
                        holdout=4, measure="wape", methods=["single_exponential_smoothing"])
    with pytest.raises(eb.ModelError, match="regressors"):
        eb.forecast(data, id="store", regressors=[{"column": "sales"}])
    with pytest.raises(eb.ModelError, match="events"):
        eb.forecast(data, id="store", events=[{"name": "sale", "start": 1}])
    for invalid_id in ["", "   ", 7]:
        with pytest.raises(eb.ModelError, match="non-empty"):
            eb.forecast(data, id=invalid_id)
    with pytest.raises(ValueError, match="file"):
        eb.forecast([1, 2, 3, 4], id="store")
    with pytest.raises(eb.ModelError, match="chronos_model"):
        eb.forecast([1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0], methods=["chronos_bolt"], chronos_model="timesfm")
    data.write_text("store,month,sales\n")
    with pytest.raises(eb.ModelError, match="no rows"):
        eb.forecast(data, id="store", time="month", value="sales")


def test_expanding_window_forecast_and_panel(tmp_path):
    values = [100.0 + t for t in range(24)]
    options = dict(horizon=3, backtest_length=5, stride=2, measure="wape",
                   methods=["single_moving_average"])
    f = eb.forecast(values, **options)
    bt = f["backtest"]
    assert [fold["origin"] for fold in bt["folds"]] == [19, 21, 23]
    assert [fold["horizon"] for fold in bt["folds"]] == [3, 3, 1]
    assert [lead["metrics"]["n"] for lead in bt["methods"][0]["per_horizon"]] == [3, 2, 2]
    assert bt["methods"][0]["aggregate"]["n"] == 7
    assert "methods" not in bt["folds"][0]  # compact MCP/Python response
    data = tmp_path / "panel.csv"
    data.write_text("id,period,value\n" + "".join(f"a,{t+1},{v}\n" for t, v in enumerate(values)))
    p = eb.forecast(data, id="id", time="period", value="value", **options)
    assert p["summary"]["failed"] == 0
    assert p["series"][0]["backtest"] == bt
    for bad in [dict(stride=2), dict(backtest_length=5, holdout=3),
                dict(backtest_length=0), dict(backtest_length=5, stride=0),
                dict(backtest_length=-1), dict(backtest_length=1.5)]:
        with pytest.raises(eb.ModelError):
            eb.forecast(values, **bad)


def test_prometheus_fetch_then_panel_forecast(tmp_path):
    import json
    import threading
    from http.server import BaseHTTPRequestHandler, HTTPServer

    start = 1704067200
    body = json.dumps({"status": "success", "data": {"resultType": "matrix", "result": [
        {"metric": {"__name__": "load", "instance": name},
         "values": [[start + t * 60, str(base + t)] for t in range(8)]}
        for name, base in [("north", 100), ("south", 1000)]
    ]}}).encode()

    class Handler(BaseHTTPRequestHandler):
        def do_GET(self):
            assert self.path.startswith("/api/v1/query_range?")
            self.send_response(200)
            self.send_header("Content-Length", str(len(body)))
            self.end_headers()
            self.wfile.write(body)

        def log_message(self, *args):
            pass

    server = HTTPServer(("127.0.0.1", 0), Handler)
    server.timeout = 5
    thread = threading.Thread(target=server.handle_request, daemon=True)
    thread.start()
    try:
        output = tmp_path / "metrics.csv"
        fetched = eb.fetch("prometheus", output,
                           endpoint=f"http://127.0.0.1:{server.server_port}",
                           query="load", start=start, end=start + 7 * 60, step=60)
    finally:
        thread.join(timeout=6)
        server.server_close()
    assert fetched["time_column"] == "timestamp"
    assert fetched["id_column"] == "id" and fetched["series"] == 2
    assert fetched["values"] == 16
    p = eb.forecast(output, id=fetched["id_column"], time=fetched["time_column"],
                    value=fetched["column"], horizon=2, methods=["single_moving_average"])
    assert p["summary"]["failed"] == 0
    assert p["summary"]["series"] == 2
    assert all(s["forecast"][0]["period"] == str(start + 8 * 60) for s in p["series"])


def test_refresh_data_writes_snapshot_then_runs_offline(tmp_path):
    import json
    import threading
    from http.server import BaseHTTPRequestHandler, HTTPServer

    body = json.dumps({"status": "success", "data": {"resultType": "matrix", "result": [
        {"metric": {"job": "a"}, "values": [[0, "1"], [60, "2"]]}]}}).encode()

    class Handler(BaseHTTPRequestHandler):
        def do_GET(self):
            self.send_response(200)
            self.send_header("Content-Length", str(len(body)))
            self.end_headers()
            self.wfile.write(body)

        def log_message(self, *args):
            pass

    server = HTTPServer(("127.0.0.1", 0), Handler)
    server.timeout = 5
    path = tmp_path / "m.8ball.yaml"
    path.write_text(
        "schema: 8ball/v0\nname: snap\nsettings: { trials: 100, seed: 1 }\n"
        "assumptions:\n  x: { dist: { type: normal, mean: 1, sd: 1 } }\noutputs: { x: {} }\n"
        "data:\n  load:\n    source: load.csv\n"
        f"    fetch: {{ source: prometheus, endpoint: 'http://127.0.0.1:{server.server_port}', "
        "query: up, start: 0, end: 60, step: 60 }\n")
    m = eb.Model.load(path)
    assert "E015" in [d["code"] for d in m.validate()]
    thread = threading.Thread(target=server.handle_request, daemon=True)
    thread.start()
    try:
        refreshed = m.refresh_data()
    finally:
        thread.join(timeout=6)
        server.server_close()
    assert refreshed[0]["name"] == "load" and refreshed[0]["values"] == 2
    assert (tmp_path / "load.csv.meta.json").exists()
    assert m.ok
    assert m.run().attribution[0].startswith("load: Prometheus")
    with pytest.raises(eb.ModelError):
        m.refresh_data(["x"])


def test_bottom_up_reconciliation():
    edges = [{"parent": "total", "child": name} for name in ["a", "b"]]
    leaves = [
        {"id": "a", "labels": ["next"], "forecast": [5], "paths": [[0], [10]]},
        {"id": "b", "labels": ["next"], "forecast": [5], "paths": [[10], [0]]},
    ]
    r = eb.reconcile(leaves, edges, interval=0.8)
    total = next(s for s in r["series"] if s["id"] == "total")
    assert total["forecast"] == [10]
    assert total["paths"] == [[10], [10]]
    assert total["lower"] == total["upper"] == [10]
    assert r == eb.call("reconcile_forecasts", series=leaves, hierarchy=edges, interval=0.8)
    for leaf in leaves:
        leaf.pop("paths")
    r = eb.reconcile(leaves, edges)
    assert r["interval"] is None
    assert all("lower" not in s and "paths" not in s for s in r["series"])
    with pytest.raises(eb.ModelError, match="missing leaf"):
        eb.reconcile(leaves[:1], edges)
    leaves[1]["labels"] = ["wrong period"]
    with pytest.raises(eb.ModelError, match="unaligned"):
        eb.reconcile(leaves, edges)


def test_projection_reconciliation():
    edges = [{"parent": "total", "child": name} for name in ["a", "b"]]
    nodes = [
        {"id": "total", "labels": ["next"], "forecast": [10]},
        {"id": "a", "labels": ["next"], "forecast": [4]},
        {"id": "b", "labels": ["next"], "forecast": [5]},
    ]
    r = eb.reconcile(nodes, edges, method="wls_struct")
    got = {s["id"]: s["forecast"][0] for s in r["series"]}
    assert abs(got["total"] - 9.5) < 1e-12 and abs(got["a"] - 4.25) < 1e-12
    assert next(s for s in r["series"] if s["id"] == "total")["base"] == [10]
    with pytest.raises(eb.ModelError, match="level"):
        eb.reconcile(nodes, edges, method="middle_out")


def test_non_negative_reconciliation():
    edges = [{"parent": "total", "child": name} for name in ["a", "b"]]
    nodes = [
        {"id": "total", "labels": ["next"], "forecast": [1]},
        {"id": "a", "labels": ["next"], "forecast": [-2]},
        {"id": "b", "labels": ["next"], "forecast": [0.5]},
    ]
    assert min(s["forecast"][0] for s in eb.reconcile(nodes, edges, method="ols")["series"]) < 0
    r = eb.reconcile(nodes, edges, method="ols", non_negative=True)
    got = {s["id"]: s["forecast"][0] for s in r["series"]}
    assert got["a"] == 0 and abs(got["b"] - 0.75) < 1e-12 and got["total"] == got["b"]


def test_forecast_hierarchy_from_keys_is_coherent(tmp_path):
    root = os.path.join(os.path.dirname(__file__), "..", "..", "templates")
    r = eb.forecast_hierarchy(os.path.join(root, "data", "region-product-sales.csv"),
                              keys=["region", "product"], crossed=True, horizon=3, paths=200,
                              methods=["single_exponential_smoothing"])
    nodes = {s["id"]: s for s in r["reconciliation"]["series"]}
    assert set(nodes) >= {"total", "region=north", "product=tools"}
    for k in range(3):
        regions = nodes["region=north"]["forecast"][k] + nodes["region=south"]["forecast"][k]
        assert abs(regions - nodes["total"]["forecast"][k]) < 1e-9
    assert nodes["total"]["lower"][0] < nodes["total"]["forecast"][0] < nodes["total"]["upper"][0]
    assert "paths" not in nodes["total"]


def test_fit():
    fits = eb.fit([2.1, 2.5, 1.9, 3.2, 2.8, 2.2, 2.6, 2.4, 3.0, 2.7])
    assert fits[0]["dist"]["type"] and fits[0]["ranked"]
    # Kernel density is listed last and not ranked (no AIC).
    assert fits[-1]["dist"]["type"] == "kde" and not fits[-1]["ranked"] and fits[-1]["aic"] is None


def test_statistical_test_on_data_columns(tmp_path):
    p = tmp_path / "trial.csv"
    p.write_text("arm,score,before,after\nA,5.1,10,11.2\nA,4.9,12,12.5\nA,5.6,9,10.1\nA,,11,12.0\n"
                 "A,5.8,13,13.9\nB,6.2,10,10.8\nB,6.8,14,15.1\nB,7.1,8,9.6\nB,6.5,12,12.2\nB,7.4,11,12.9\n")
    r = eb.test(p, "t", "score", group="arm")
    assert r["test"] == "Welch two-sample t-test" and r["missing"] == 1
    assert [s["n"] for s in r["samples"]] == [4, 5]
    assert r["p_value"] < 0.05 and r["effect_size_name"] == "cohens_d"
    assert {c["check"] for c in r["checks"]} == {"normality", "equal_variances"}
    s = eb.test(p, "t", "score", group="arm", equal_var=True)
    assert s["df"] == 7 and s["test"].startswith("Student")
    c = eb.test(p, "spearman", "before", value2="after")
    assert c["statistic"] > 0.9 and c["df"] == 8
    with pytest.raises(eb.ModelError, match="needs `value2`"):
        eb.test(p, "pearson", "before")
    g = eb.test(p, "spearman", "before", value2="after", alternative="greater")
    assert g["alternative"] == "greater" and g["p_value"] < c["p_value"]


def test_posthoc_and_regression(tmp_path):
    p = tmp_path / "plants.csv"
    rows = [("a", 10.1, 1), ("a", 9.6, 2), ("a", 10.8, 3), ("a", 9.9, 4), ("b", 12.9, 1), ("b", 13.4, 2),
            ("b", 12.2, 3), ("b", 13.1, 4), ("c", 10.9, 1), ("c", 11.3, 2), ("c", 10.2, 3), ("c", 11.0, 4)]
    p.write_text("plant,yield,dose\n" + "".join(f"{a},{y},{d}\n" for a, y, d in rows))
    t = eb.test(p, "tukey", "yield", group="plant")
    assert [(c["a"], c["b"]) for c in t["pairwise"]] == [("a", "b"), ("a", "c"), ("b", "c")]
    assert t["pairwise"][0]["significant"] and t["pairwise"][0]["ci_high"] < 0
    d = eb.test(p, "dunn", "yield", group="plant", p_adjust="bonferroni")
    assert all("p_unadjusted" in c for c in d["pairwise"])
    r = eb.regress(p, "yield", ["dose", "plant"], reference={"plant": "c"})
    assert [c["term"] for c in r["coefficients"]] == ["Intercept", "dose", "plant[T.a]", "plant[T.b]"]
    assert 0 < r["r2"] <= 1 and r["n"] == 12
    with pytest.raises(eb.ModelError, match="binary outcome"):
        eb.regress(p, "plant", "dose", logistic=True)



def test_resample_and_preview_data():
    templates = Path(__file__).resolve().parents[2] / "templates"
    r = eb.resample(templates / "data" / "daily-shop-sales.csv", "monthly", "sum")
    assert r["frequency"] == "monthly" and r["name"] == "units"
    assert (r["labels"][0], r["values"][0]) == ("2024-01-01", 11955.0)
    with pytest.raises(eb.ModelError, match="week_end only applies"):
        eb.resample(templates / "data" / "daily-shop-sales.csv", "monthly", "sum", week_end="wed")
    m = eb.Model.load(templates / "toledo-gas.8ball.yaml")
    p = m.preview_data("usage", rows=2)
    assert p["total_rows"] == 72 and len(p["rows"]) == 2 and p["columns"][0] == "month"
    f = m.preview_data("usage", steps=[{"filter": {"expr": "permits > 40"}}])
    assert f["steps"][0]["kind"] == "filter" and 0 < f["total_rows"] == len(f["rows"]) < 72


def test_estimate_elasticity_and_lift(tmp_path):
    data = Path(__file__).resolve().parents[2] / "templates" / "data"
    e = eb.estimate_elasticity(data / "beauty-mascara-weekly-sales.csv", "units", "price", promotion="promotion",
                               seasonality="month", holidays=data / "us-retail-holidays.csv")
    el = e["elasticity"]
    assert el["term"] == "log_price" and el["ci_low"] < -2.8 < el["ci_high"]
    assert "holiday" in [c["term"] for c in e["regression"]["coefficients"]]
    lift = eb.estimate_lift(data / "beauty-serum-weekly-sales.csv", "units", "promotion", seasonality="month",
                            dip_periods=2)
    assert len(lift["promotions"]) == 11 and lift["average_lift"]["ci_low"] < 0.45 < lift["average_lift"]["ci_high"]
    p = tmp_path / "zero.csv"
    p.write_text("week,price,units\n2024-01-01,2,0\n2024-01-08,2.5,4\n2024-01-15,3,3\n")
    with pytest.raises(eb.ModelError, match="units must be > 0"):
        eb.estimate_elasticity(p, "units", "price")

def test_prepare_runs_steps_and_reports_rows_per_step(tmp_path):
    p = tmp_path / "sales.csv"
    p.write_text("region,month,units\nWest,2024-01,3\nEast,2024-01,\nWest,2024-02,5\nEast,2024-02,7\n")
    steps = [{"drop_missing": {}},
             {"aggregate": {"by": ["region"], "columns": {"total": {"column": "units", "how": "sum"}}}}]
    r = eb.prepare(p, steps)
    assert r["columns"] == ["region", "total"]
    assert r["rows"] == [["West", 8.0], ["East", 7.0]]
    assert [(s["rows_in"], s["rows_out"]) for s in r["steps"]] == [(4, 3), (3, 2)]
    assert eb.prepare(p, steps, rows=1)["rows"] == [["West", 8.0]]
    with pytest.raises(eb.ModelError, match=r"prepare step 1 \(select\): no column 'unit'"):
        eb.prepare(p, [{"select": ["unit"]}])


def test_interface_parity_with_mcp():
    """Every MCP tool is reachable from the Python API (by a method or eb.call)."""
    covered = {
        "model_schema": eb.schema, "list_templates": eb.templates, "get_template": eb.Model.from_template,
        "validate_model": eb.Model.validate, "run_simulation": eb.Model.run, "sensitivity": eb.Model.tornado,
        "optimize": eb.Model.optimize, "efficient_frontier": eb.Model.frontier, "forecast_data": eb.forecast, "fit_distribution": eb.fit,
        "reconcile_forecasts": eb.reconcile, "classify_items": eb.classify,
        "forecast_hierarchy": eb.forecast_hierarchy,
        "decision_table": eb.Model.decision_table, "two_dimensional_simulation": eb.Model.simulate_2d,
        "write_report": eb.Model.report, "scenario_discovery": eb.Model.discover,
        "value_of_information": eb.Model.value_of_information, "fetch_data": eb.fetch,
        "decision_tree": eb.Model.decision_tree,
        "bootstrap": eb.Model.bootstrap, "statistical_test": eb.test,
        "refresh_data": eb.Model.refresh_data, "list_data_sources": eb.data_sources,
        "import_excel": eb.import_excel, "prepare_data": eb.prepare, "resample_data": eb.resample,
        "regression": eb.regress,
        "estimate_elasticity": eb.estimate_elasticity, "estimate_lift": eb.estimate_lift,
        "compare_runs": eb.compare,
        "run_scenarios": eb.Model.scenarios, "diff_models": eb.diff,
    }
    assert {t["name"] for t in eb.tools()} == set(covered)


def test_decision_tree_template():
    t = eb.Model.from_template("product-launch-decision-tree").decision_tree()
    assert abs(t["value"] - 352.5) < 1e-9
    assert [(c["node"], c["option"]) for c in t["policy"]] == [
        ("plan", "test market first"), ("after_positive", "launch"), ("after_negative", "license")]
    assert abs(next(e["evpi"] for e in t["evpi"]["nodes"] if e["node"] == "market") - 254.25) < 1e-9
    s = eb.Model.from_template("product-launch-decision-tree-simulated").decision_tree(trials=2000, seed=1)
    assert s["simulation"]["trials"] == 2000 and s["std_error"] > 0
    assert s["policy"][0]["option"] == "test market first"


def test_discovery_and_value_of_information(tmp_path):
    m = eb.Model.from_template("inventory-order")
    d = m.discover("profit", below=20000, trials=5000, seed=1)
    assert d["trajectory"] and d["base_rate"] > 0
    assert d["trajectory"][d["suggested"]]["limits"][0]["assumption"] == "demand"
    v = m.value_of_information("profit", levels=4, trials=4000, seed=1)
    assert v["evpi"] > 0
    assert v["evppi"][0]["assumption"] == "demand"


def test_risk_var_and_cvar():
    m = eb.Model.from_dict({
        "schema": "8ball/v0", "name": "r",
        "assumptions": {"z": {"dist": {"type": "normal", "mean": 0, "sd": 1}}},
        "formulas": {"plain": "z"},
        "outputs": {"z": {"risk": {"confidence": 0.95}}, "plain": {}},
    })
    r = m.run(trials=50_000, seed=2)
    z = r["z"]
    assert z.var == pytest.approx(-1.645, abs=0.03)
    assert z.cvar == pytest.approx(-2.063, abs=0.04)
    assert z.var == pytest.approx(z.percentile(0.05))
    assert z.risk["tail"] == "lower"
    assert r["plain"].risk is None and r["plain"].var is None and r["plain"].cvar is None


def test_max_drawdown_for_per_period_outputs():
    m = eb.Model.from_dict({
        "schema": "8ball/v0", "name": "dd", "timeline": {"periods": 5},
        "formulas": {"hill": "10 - (PERIOD() - 3) ^ 2", "total": "SUM(hill)"},
        "outputs": {"hill": {"risk": {}}, "total": {"risk": {}}},
    })
    r = m.run(trials=100, seed=1)
    assert r["hill"].max_drawdown == {"mean": 4.0, "p50": 4.0, "p95": 4.0, "p99": 4.0}
    assert r["total"].max_drawdown is None and r["total"].var is not None


def test_optimize_cvar_objective_and_table():
    m = eb.Model.from_dict({
        "schema": "8ball/v0", "name": "mix",
        "settings": {"trials": 3000, "seed": 5, "sampling": "latin_hypercube"},
        "assumptions": {
            "a": {"dist": {"type": "normal", "mean": 10, "sd": 10}},
            "b": {"dist": {"type": "normal", "mean": 10, "sd": 20}},
        },
        "formulas": {"ret": "w * a + (1 - w) * b"},
        "outputs": {"ret": {"risk": {}}},
        "decisions": {"w": {"type": "continuous", "min": 0, "max": 1}},
        "optimize": {
            "objectives": [{"maximize": {"output": "ret", "stat": "cvar"}}],
            "trials_per_candidate": 3000, "max_candidates": 60,
        },
    })
    assert m.ok
    best = m.optimize()["best"]
    assert best["decisions"]["w"] == pytest.approx(0.8, abs=0.06)  # least-risk mix
    r = m.optimize(islands=3)
    assert r["best"]["decisions"]["w"] == pytest.approx(0.8, abs=0.06)
    assert r == m.optimize(islands=3)  # deterministic for a seed
    assert m.decision_table(["w"], "ret", stat="cvar", points=6)["best"]["w"] == 0.8


def test_frontier_of_cvar_allocation():
    m = eb.Model.from_template("cvar-allocation")
    f = m.frontier(points=4, max_candidates=40, trials=2000)
    pts = f["points"]
    assert len(pts) >= 3 and all(p["feasible"] for p in pts)
    means = [p["objectives"][0] for p in pts]
    assert means == sorted(means, reverse=True)  # best mean first, then safer mixes
    assert f == m.frontier(points=4, max_candidates=40, trials=2000)  # deterministic for a seed


def test_process_assumption_gbm():
    m = eb.Model.from_dict({
        "schema": "8ball/v0", "name": "walk", "timeline": {"periods": 12},
        "assumptions": {"price": {"process": {"type": "gbm", "start": 100, "drift": 0.01, "volatility": 0.05}}},
        "outputs": {"price": {}},
    })
    assert m.ok
    r = m.run(trials=20_000, seed=4)
    assert r["price"].mean == pytest.approx(100 * math.exp(0.12), rel=0.005)
    bad = eb.Model.from_dict({"schema": "8ball/v0", "name": "x",
                              "assumptions": {"p": {"process": {"type": "gbm", "start": 100, "drift": 0, "volatility": 0.1}}},
                              "outputs": {"p": {}}})
    assert not bad.ok and any(d["code"] == "E014" for d in bad.validate())


def test_forecast_garch_volatility():
    import pathlib
    data = pathlib.Path(__file__).resolve().parents[2] / "templates" / "data" / "garch-returns.csv"
    f = eb.forecast(str(data), horizon=5, methods=["garch"])
    vols = [row["volatility"] for row in f["forecast"]]
    assert len(vols) == 5 and all(0.5 < v < 3 for v in vols)
    assert f["best"]["method"] == "GARCH(1,1)"


def test_forecast_summaries_and_coverage(tmp_path):
    eb.Model.from_template("airline-capacity", write_to=str(tmp_path))
    path = next(tmp_path.glob("*.8ball.yaml"))
    m = eb.Model.load(path)
    f = m.run(trials=500, seed=1).forecasts[0]
    assert f["name"] == "demand" and f["observations"] > 100 and "calibration" not in f
    # Holdout scores one window: the sum and mean over it are inside the interval or not.
    a = f["aggregate_coverage"]
    assert a["windows"] == 1 and a["level"] == 0.95 and a["sum"] in (0.0, 1.0)
    text = path.read_text().replace(
        "validation: { kind: holdout, size: 12 }",
        "methods: [holt_winters_multiplicative]\n    validation: { kind: rolling_windows, size: 24, stride: 2 }",
    )
    path.write_text(text)
    f = eb.Model.load(path).run(trials=500, seed=1).forecasts[0]
    c = f["calibration"]
    assert [v["level"] for v in c["coverage"]] == [0.8, 0.95]
    assert 0 <= c["coverage"][0]["model"] <= 1
    a = f["aggregate_coverage"]
    assert a["interval_method"] == c["interval_method"] and a["windows"] > 1
    assert 0 <= a["sum"] <= 1 and 0 <= a["mean"] <= 1


def test_encrypted_model_and_data_round_trip(tmp_path, monkeypatch):
    monkeypatch.delenv("EIGHTBALL_PASSPHRASE", raising=False)
    m = eb.Model.from_template("toledo-gas", write_to=str(tmp_path))
    plain = m.run(trials=300, seed=5)
    plain_values = plain.values("purchase_cost")
    data = tmp_path / "data" / "toledo-gas.csv"
    eb._native.write_text(str(data) + ".age", data.read_text(), "py pass")
    data.unlink()
    os.remove(m.path)
    enc = eb.Model(m.text.replace("data/toledo-gas.csv", "data/toledo-gas.csv.age"), passphrase="py pass")
    path = tmp_path / "gas.8ball.yaml.age"
    enc.save(path)
    assert path.read_bytes().startswith(b"age-encryption.org/v1")
    assert not (tmp_path / "gas.8ball.yaml").exists() and not data.exists()

    loaded = eb.Model.load(path, passphrase="py pass")
    r = loaded.run(trials=300, seed=5)
    assert r.receipt["outputs_sha256"] == plain.receipt["outputs_sha256"]
    assert r.values("purchase_cost") == plain_values
    with pytest.raises(ValueError, match="wrong passphrase"):
        eb.Model.load(path, passphrase="nope")
    monkeypatch.setenv("EIGHTBALL_PASSPHRASE", "py pass")
    assert eb.Model.load(path).text == loaded.text
    assert eb.call("run_simulation", path=str(path), trials=300, seed=5)["receipt"]["outputs_sha256"] == \
        plain.receipt["outputs_sha256"]


def _chronos2_installed():
    if os.environ.get("EIGHTBALL_MODEL_DIR"):
        cache = Path(os.environ["EIGHTBALL_MODEL_DIR"])
    elif sys.platform == "darwin":
        cache = Path.home() / "Library/Caches/8ball/models"
    elif sys.platform == "win32":
        cache = Path(os.environ.get("LOCALAPPDATA", "")) / "8ball/models"
    else:
        cache = Path(os.environ.get("XDG_CACHE_HOME", Path.home() / ".cache")) / "8ball/models"
    # shortcut: checks the file exists, not its SHA-256; the Rust loader verifies it.
    return (cache / "chronos-2-small-ddec0131.onnx").exists()


def _demand_file(tmp_path, future):
    rows = ["month,demand,price"]
    for t in range(48 + future):
        price = 10 + 2 * (t // 6 % 3)
        demand = "" if t >= 48 else 200 - 6 * price
        rows.append(f"{2020 + t // 12}-{1 + t % 12:02d}-01,{demand},{price}")
    path = tmp_path / "demand.csv"
    path.write_text("\n".join(rows) + "\n")
    return path


CHRONOS2 = dict(value="demand", time="month", horizon=6, methods=["chronos_bolt"],
                chronos_model="chronos-2-small", regressors=[{"column": "price"}])


def test_chronos2_needs_future_regressor_values(tmp_path):
    with pytest.raises(eb.ModelError, match="known future values for all 6 forecast periods"):
        eb.forecast(_demand_file(tmp_path, 3), **CHRONOS2)


@pytest.mark.skipif(not _chronos2_installed(), reason="chronos-2-small is not installed")
def test_chronos2_forecasts_with_known_future_covariates(tmp_path):
    f = eb.forecast(_demand_file(tmp_path, 6), **CHRONOS2)
    assert f["best"]["method"] == "Chronos-2 Small"
    assert f["observations"] == 48
    assert [row["period"] for row in f["forecast"]][:2] == ["2024-01-01", "2024-02-01"]


def test_forecast_regression_arima_reports_coefficients(tmp_path):
    rng = __import__("random").Random(7)
    price, u, rows = [], 0.0, []
    for i in range(72):
        p = 10 + 6 * rng.random()
        u = 0.7 * u + 8 * (rng.random() - 0.5)
        price.append(p)
        rows.append(f"{2019 + i // 12}-{i % 12 + 1:02d}-01,{300 - 8 * p + u},{p}\n")
    f = tmp_path / "sales.csv"
    f.write_text("month,sales,price\n" + "".join(rows))
    r = eb.forecast(f, horizon=3, value="sales", methods=["regression_arima"], regressors=[{"column": "price"}])
    assert r["best"]["method"].startswith("Regression with ARIMA")
    c = r["regression_arima"]["coefficients"][0]
    assert c["term"] == "price" and c["std_error"] > 0 and -9 < c["value"] < -7
    assert len(r["forecast"]) == 3
    assert "regression_arima" not in eb.forecast(f, horizon=3, value="sales", methods=["single_exponential_smoothing"])


def test_forecast_events_from_holiday_file(tmp_path):
    sales = [100 + i + (40 if i % 12 == 11 else 0) for i in range(48)]
    labels = [f"{2020 + i // 12}-{i % 12 + 1:02d}-01" for i in range(48)]
    xmas = tmp_path / "xmas.csv"
    xmas.write_text("date,holiday\n" + "".join(f"{y}-12-25,1\n" for y in range(2020, 2025)))
    f = eb.forecast(sales, horizon=12, labels=labels, events_from=xmas)
    explicit = eb.forecast(
        sales, horizon=12, labels=labels,
        events=[{"name": "xmas", "start": "2020-12", "dates": ["2021-12", "2022-12", "2023-12", "2024-12"]}],
    )
    assert f["forecast"] == explicit["forecast"]
    assert f["events"][0]["name"] == "xmas"


def test_forecast_resample_daily_to_monthly_matches_monthly_totals(tmp_path):
    days = [(y, m, d) for y in range(2021, 2024) for m in range(1, 13) for d in range(1, 29)]
    values = [40 + (m % 12) * 2 + d % 5 for (_, m, d) in days]
    daily = tmp_path / "daily.csv"
    daily.write_text("date,units\n" + "".join(f"{y}-{m:02d}-{d:02d},{v}\n" for (y, m, d), v in zip(days, values)))
    months = [f"{y}-{m:02d}-01" for y in range(2021, 2024) for m in range(1, 13)]
    totals = [sum(v for (y, m, _), v in zip(days, values) if f"{y}-{m:02d}-01" == mo) for mo in months]
    kw = dict(horizon=3, methods=["single_exponential_smoothing"])
    f = eb.forecast(daily, resample={"to": "monthly", "how": "sum"}, **kw)
    assert f["forecast"] == eb.forecast(totals, labels=months, **kw)["forecast"]
    with pytest.raises(eb.ModelError, match="upsampling"):
        eb.forecast(totals, labels=months, resample={"to": "weekly", "how": "mean"}, **kw)


def test_data_sources_lists_the_catalog():
    rows = {r["name"]: r for r in eb.data_sources()}
    assert rows["bls"]["key"] == "optional" and rows["eia"]["key"] == "required"
    assert "non-commercial" in rows["open_meteo"]["licence"]
    assert rows["holidays_govuk"]["example"]["provider"] == "govuk"


@pytest.mark.parametrize("template_id", ["fx-exposed-cash-flow", "weather-driven-demand", "holiday-aware-sales", "cpi-indexed-contract"])
def test_fetched_data_templates_run_offline_from_their_snapshots(template_id, tmp_path):
    for m in (eb.Model.from_template(template_id), eb.Model.from_template(template_id, write_to=str(tmp_path))):
        assert m.validate() == []
        r = m.run(trials=500, seed=1)
        assert len(r.attribution) == 1


@pytest.mark.parametrize("template_id, sources", [
    ("beauty-product-launch", 0), ("beauty-shade-range-inventory", 0), ("beauty-holiday-gift-sets", 0),
    ("beauty-trade-promotion-roi", 0), ("beauty-influencer-marketing-mix", 0), ("beauty-ingredient-cost-risk", 2),
    ("beauty-trade-promotion-roi-estimated", 0), ("beauty-product-launch-estimated", 0),
])
def test_beauty_templates_validate_and_run(template_id, sources, tmp_path):
    for m in (eb.Model.from_template(template_id), eb.Model.from_template(template_id, write_to=str(tmp_path))):
        assert m.validate() == []
        r = m.run(trials=500, seed=1)
        assert len(r.attribution) == sources


@pytest.mark.parametrize("template_id", [
    "nail-gel-polish-launch", "nail-salon-unit-economics", "nail-press-on-dtc-subscription",
    "nail-shade-seasonality-inventory", "nail-salon-expansion-scenarios",
    "nail-reformulation-compliance",
])
def test_nail_templates_validate_and_run(template_id, tmp_path):
    for m in (eb.Model.from_template(template_id), eb.Model.from_template(template_id, write_to=str(tmp_path))):
        assert m.validate() == []
        m.run(trials=500, seed=7)


@pytest.mark.parametrize("template_id", [
    "winery-frost-yield-risk", "winery-barrel-aging-cash",
    "winery-club-vs-three-tier", "winery-vineyard-buy-vs-contract",
    "winery-packaging-cost-lock",
    # Wine club retention and growth (e43).
    "winery-club-growth-ltv", "winery-club-design", "winery-club-retention-spend",
    "winery-club-tiers", "winery-club-acquisition-mix", "winery-club-loyalty-points",
])
def test_winery_templates_validate_and_run(template_id, tmp_path):
    for m in (eb.Model.from_template(template_id), eb.Model.from_template(template_id, write_to=str(tmp_path))):
        assert m.validate() == []
        m.run(trials=500, seed=7)


@pytest.mark.parametrize("template_id", [
    "beverage-retail-launch", "beverage-copacker-vs-own-line", "beverage-kombucha-shelf-life",
    "beverage-ingredient-cost-risk", "beverage-dtc-subscription",
])
def test_beverage_templates_validate_and_run(template_id, tmp_path):
    for m in (eb.Model.from_template(template_id), eb.Model.from_template(template_id, write_to=str(tmp_path))):
        assert m.validate() == []
        m.run(trials=500, seed=7)


@pytest.mark.parametrize("template_id", [
    # Real estate, residential (e41).
    "re-res-single-family-rental", "re-res-small-multifamily-value-add", "re-res-fix-and-flip",
    "re-res-build-to-rent", "re-res-rent-vs-buy",
    # End of real estate, residential.
])
def test_real_estate_templates_validate_and_run(template_id, tmp_path):
    for m in (eb.Model.from_template(template_id), eb.Model.from_template(template_id, write_to=str(tmp_path))):
        assert m.validate() == []
        m.run(trials=500, seed=7)


@pytest.mark.parametrize("template_id, sources", [
    ("re-com-office-lease-renew-vs-relocate", 0), ("re-com-multi-tenant-acquisition", 0),
    ("re-com-industrial-development", 1), ("re-com-refinance-rate-risk", 1),
    ("re-com-deal-portfolio", 0),
])
def test_commercial_real_estate_templates_validate_and_run(template_id, sources, tmp_path):
    for m in (eb.Model.from_template(template_id), eb.Model.from_template(template_id, write_to=str(tmp_path))):
        assert m.validate() == []
        r = m.run(trials=500, seed=7)
        assert len(r.attribution) == sources


@pytest.mark.parametrize("template_id", [
    "da-market-test-value", "da-grape-contract-risk-attitude", "da-kombucha-pilot-options",
    "da-winery-capital-portfolio", "da-sensitivity-and-scenarios",
])
def test_decision_analysis_templates_validate_and_run(template_id, tmp_path):
    for m in (eb.Model.from_template(template_id), eb.Model.from_template(template_id, write_to=str(tmp_path))):
        assert m.validate() == []
        m.run(trials=500, seed=7)


FUTURA_XLSX = Path(__file__).resolve().parents[2] / "specs/epics/e15-excel-model-import/spike/fixtures/futura-apartments.xlsx"
FUTURA_UNCERTAIN = [
    {"cell": "Model!C5", "name": "units_rented", "dist": {"type": "uniform_discrete", "min": 30, "max": 40}},
    {"cell": "Model!C7", "name": "operating_costs", "dist": {"type": "normal", "mean": 15000, "sd": 1000}},
]


def test_import_excel_reproduces_the_template():
    m, report = eb.import_excel(FUTURA_XLSX, uncertain=FUTURA_UNCERTAIN)
    assert report["summary"]["converted"] == 2 and report["cells"] == []
    assert report["names"]["Model!C7"] == "operating_costs"
    shas = lambda r: [r.receipt["outputs_sha256"][o] for o in r.outputs]
    assert shas(m.run(seed=1)) == shas(eb.Model.from_template("futura-apartments").run(seed=1))


def test_import_excel_ref_as_missing():
    book = Path(__file__).resolve().parents[2] / "crates/eightball-excel/tests/fixtures/refused_raw.xlsx"
    reason = lambda report: next(c for c in report["cells"] if c["cell"] == "Model!B5")["reason"]
    assert reason(eb.import_excel(book)[1]) == "#REF! (reference to deleted cells)"
    assert reason(eb.import_excel(book, ref_as_missing=True)[1]) == "#REF! treated as missing"


def test_import_excel_writes_files_and_reports_errors(tmp_path):
    out = tmp_path / "futura.8ball.yaml"
    m, report = eb.import_excel(FUTURA_XLSX, outputs=["Model!C9"], output_model=out)
    assert m.path == str(out) and (tmp_path / "futura.import.json").exists()
    assert list(m.run(trials=10, seed=1).outputs) == ["profit_or_loss_per_month"]
    with pytest.raises(eb.ModelError, match="already exists"):
        eb.import_excel(FUTURA_XLSX, output_model=out)
    eb.import_excel(FUTURA_XLSX, output_model=out, overwrite=True)
    with pytest.raises(eb.ModelError, match="cannot read"):
        eb.import_excel(tmp_path / "missing.xlsx")
    with pytest.raises(eb.ModelError, match="no sheet named 'Nope'"):
        eb.import_excel(FUTURA_XLSX, outputs=["Nope!C9"])
    with pytest.raises(eb.ModelError, match="it is a formula cell"):
        eb.import_excel(FUTURA_XLSX, uncertain=[{"cell": "Model!C6", "name": "x", "dist": {"type": "normal", "mean": 1, "sd": 1}}])


def test_compare_flags_a_difference_beyond_monte_carlo_error(tmp_path):
    def model(mean):
        return eb.Model.from_dict({
            "schema": "8ball/v0", "name": "c",
            "assumptions": {"x": {"dist": {"type": "normal", "mean": mean, "sd": 10}}},
            "outputs": {"x": {}},
        })
    base = model(100).run(trials=10_000, seed=1)
    same = tmp_path / "same.json"
    same.write_text(json.dumps(model(100).run(trials=10_000, seed=2).raw))
    shifted = model(101).run(trials=10_000, seed=3)
    c = eb.compare(base, same, shifted, labels=["base"])
    assert [r["label"] for r in c["runs"]] == ["base", str(same), "run 3"]
    mean = next(s for s in c["outputs"][0]["stats"] if s["stat"] == "mean")
    assert mean["beyond_error"] == [None, False, True]
    p95 = next(s for s in c["outputs"][0]["stats"] if s["stat"] == "p95")
    assert p95["beyond_error"] == [None, None, None]


def test_fast_arima_search_reports_a_selection_check():
    path = os.path.join(os.path.dirname(__file__), "..", "..", "templates", "data", "store-sales.csv")
    r = eb.forecast(path, 3, id="store", methods=["arima"], arima_search="fast")
    check = r["summary"]["arima_search_check"]
    assert 1 <= check["sampled"] <= 20 and 0 <= check["differing"] <= check["sampled"]
    assert "arima_search_check" not in eb.forecast(path, 3, id="store", methods=["arima"])["summary"]
    with pytest.raises(eb.ModelError, match="arima_search"):
        eb.forecast(path, 3, id="store", arima_search="slow")


def test_scenarios_run_with_common_random_numbers(tmp_path):
    m = eb.Model.from_template("saas-dcf-scenarios")
    sc = m.scenarios(trials=2000, seed=4)
    assert [s["name"] for s in sc["scenarios"]] == ["base", "bear", "bull", "higher_discount_rate"]
    assert sc["scenarios"][3]["overrides"] == ["input discount_rate: 0.1 → 0.12"]
    ev = next(o for o in sc["comparison"]["outputs"] if o["output"] == "enterprise_value")
    mean = ev["stats"][0]
    assert mean["stat"] == "mean" and mean["beyond_error"] == [None, True, True, True]
    # Each scenario equals its own run (same seed): common random numbers.
    for i, name in enumerate(["bear", "bull", "higher_discount_rate"], start=1):
        assert mean["values"][i] == m.run(trials=2000, seed=4, scenario=name)["enterprise_value"].mean
    assert m.run(trials=2000, seed=4, scenario="bear").receipt["scenario"] == "bear"
    with pytest.raises(eb.ModelError, match="E026"):
        m.run(scenario="nope")
    pdf, xlsx = tmp_path / "s.pdf", tmp_path / "s.xlsx"
    assert m.report(pdf=pdf, xlsx=xlsx, trials=500, seed=1, scenarios=True) == str(pdf)
    assert pdf.read_bytes().startswith(b"%PDF-") and xlsx.read_bytes().startswith(b"PK")


def test_diff_lists_changes_in_sentences(tmp_path):
    old = eb.Model.from_template("saas-dcf")
    new = eb.Model.from_template("saas-dcf-scenarios", write_to=str(tmp_path))
    d = eb.diff(old, new.path)
    assert d["counts"] == {"added": 3, "removed": 0, "changed": 3}
    assert "New scenario bull (2 overrides)" in [c["summary"] for c in d["changes"]]
    assert eb.diff(new.text, new)["changes"] == []
