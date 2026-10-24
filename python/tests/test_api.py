"""Python API tests (run: python -m pytest python/tests after `maturin develop`)."""

import math
import os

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


def test_forecast_values_and_files(tmp_path):
    air = [112, 118, 132, 129, 121, 135, 148, 148, 136, 119, 104, 118] * 4
    air = [v * (1 + 0.02 * i) for i, v in enumerate(air)]
    f = eb.forecast(air, horizon=6)
    assert len(f["forecast"]) == 6
    assert f["seasonal_period"] == 12
    eb.Model.from_template("airline-capacity", write_to=str(tmp_path))
    g = eb.forecast(tmp_path / "data" / "airline-passengers.csv", horizon=3, holdout=12)
    assert g["best"]["method"] == "Holt-Winters multiplicative"


def test_fit():
    fits = eb.fit([2.1, 2.5, 1.9, 3.2, 2.8, 2.2, 2.6, 2.4, 3.0, 2.7])
    assert fits[0]["dist"]["type"]


def test_interface_parity_with_mcp():
    """Every MCP tool is reachable from the Python API (by a method or eb.call)."""
    covered = {
        "model_schema": eb.schema, "list_templates": eb.templates, "get_template": eb.Model.from_template,
        "validate_model": eb.Model.validate, "run_simulation": eb.Model.run, "sensitivity": eb.Model.tornado,
        "optimize": eb.Model.optimize, "forecast_data": eb.forecast, "fit_distribution": eb.fit,
        "write_report": eb.Model.report, "scenario_discovery": eb.Model.discover,
        "value_of_information": eb.Model.value_of_information, "fetch_data": eb.fetch,
        "bootstrap": eb.Model.bootstrap,
    }
    assert {t["name"] for t in eb.tools()} == set(covered)


def test_discovery_and_value_of_information(tmp_path):
    m = eb.Model.from_template("inventory-order")
    d = m.discover("profit", below=20000, trials=5000, seed=1)
    assert d["trajectory"] and d["base_rate"] > 0
    assert d["trajectory"][d["suggested"]]["limits"][0]["assumption"] == "demand"
    v = m.value_of_information("profit", levels=4, trials=4000, seed=1)
    assert v["evpi"] > 0
    assert v["evppi"][0]["assumption"] == "demand"
