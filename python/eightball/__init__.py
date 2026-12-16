"""8ball: Monte Carlo simulation, time-series forecasting and optimization under uncertainty.

>>> import eightball as eb
>>> m = eb.Model.from_template("futura-apartments")
>>> r = m.run(trials=10_000, seed=1)
>>> r["profit"].mean, r["profit"].certainty
>>> m.optimize()                      # models with decisions + an optimize section
>>> eb.forecast([112, 118, 132, ...], horizon=12)

Everything runs locally in a native engine (Rust). The operations are the same as the
`8ball mcp` server's tools; ``eightball.call(tool, **args)`` reaches any of them directly.
"""

from __future__ import annotations

import json
import os
from dataclasses import dataclass
from typing import Any, Dict, Iterable, List, Optional, Sequence, Tuple, Union

from . import _native

__version__ = _native.__version__

__all__ = [
    "Model", "Result", "OutputStats", "ModelError", "call", "tools", "templates",
    "forecast", "forecast_hierarchy", "reconcile", "classify", "fit", "fetch", "data_sources", "schema", "test", "regress",
    "estimate_elasticity", "estimate_lift",
    "import_excel", "prepare", "resample", "compare", "diff",
]


class ModelError(ValueError):
    """The model is invalid or an operation failed; the message says why."""


def call(tool: str, passphrase: Optional[str] = None, **args: Any) -> Any:
    """Run any 8ball operation by its MCP tool name, e.g. ``call("sensitivity", path=..., method="sobol")``.

    ``passphrase`` opens encrypted ``.age`` model and data files (default: the
    ``EIGHTBALL_PASSPHRASE`` environment variable, then the OS keychain)."""
    args = {k: (os.fspath(v) if isinstance(v, os.PathLike) else v) for k, v in args.items() if v is not None}
    try:
        return json.loads(_native.call(tool, json.dumps(args), passphrase))
    except ValueError as e:  # the native layer raises ValueError with a readable message
        if isinstance(e, json.JSONDecodeError):
            raise
        raise ModelError(str(e)) from None


def tools() -> List[dict]:
    """The operation catalog: names, descriptions and JSON input schemas."""
    return json.loads(_native.tools())


def templates() -> List[dict]:
    """Bundled example models (id, name, description)."""
    return call("list_templates")["templates"]


def data_sources() -> List[dict]:
    """The admitted public data sources: name, publisher, terms_url, key (``none``, ``optional``
    or ``required``) and key_env, licence, attribution, cadence_days and an example ``fetch:``
    request. Check the licence: the Open-Meteo free tier and Nager.Date are non-commercial."""
    return call("list_data_sources")["sources"]


def schema() -> dict:
    """JSON Schema of the model format."""
    return call("model_schema")


@dataclass
class OutputStats:
    """Statistics of one simulated output."""

    name: str
    raw: dict

    @property
    def summary(self) -> dict:
        return self.raw.get("summary") or {}

    @property
    def mean(self) -> float:
        return self.summary.get("mean", float("nan"))

    @property
    def std(self) -> float:
        return self.summary.get("std", float("nan"))

    def percentile(self, p: float) -> float:
        """Percentile (0–1) from the reported set (P0…P100 in steps of 10, plus P5/P95, …)."""
        pts = {round(q, 6): v for q, v in self.raw.get("percentiles", [])}
        if round(p, 6) in pts:
            return pts[round(p, 6)]
        raise KeyError(f"P{p * 100:g} not reported; use Result.values() for any percentile")

    @property
    def certainty(self) -> Optional[float]:
        """P(output within its certainty range), when the model defines one."""
        c = self.raw.get("certainty")
        return c["certainty"] if c else None

    @property
    def risk(self) -> Optional[dict]:
        """Tail risk (confidence, tail, var, cvar), when the output declares ``risk``."""
        return self.raw.get("risk")

    @property
    def var(self) -> Optional[float]:
        """Value at Risk: the bad-tail quantile, in the output's units."""
        return self.risk["var"] if self.risk else None

    @property
    def cvar(self) -> Optional[float]:
        """Conditional VaR (expected shortfall): the mean of the trials in the bad tail."""
        return self.risk["cvar"] if self.risk else None

    @property
    def max_drawdown(self) -> Optional[dict]:
        """Per-period outputs that declare ``risk``: mean/p50/p95/p99 of each trial's largest fall from a peak."""
        return self.risk.get("max_drawdown") if self.risk else None

    @property
    def sensitivity(self) -> List[dict]:
        return self.raw.get("sensitivity", [])

    @property
    def categories(self) -> List[dict]:
        """A text output's category frequencies (``value``, ``count``, ``share``; most frequent
        first); empty for a numeric output, which has ``summary`` instead."""
        return (self.raw.get("text") or {}).get("categories", [])

    def __repr__(self) -> str:
        if self.raw.get("text") is not None:
            top = ", ".join(f"{c['value']!r} {c['share']:.1%}" for c in self.categories[:3])
            return f"<{self.name}: text, {len(self.categories)} categories ({top})>"
        return f"<{self.name}: mean {self.mean:.6g}, std {self.std:.6g}>"


class Result:
    """A simulation result: ``r["profit"]`` gives an output's statistics."""

    def __init__(self, raw: dict, model: "Model", args: dict):
        self.raw = raw
        self._model = model
        self._args = args
        self._values: Optional[Dict[str, List[float]]] = None

    @property
    def outputs(self) -> Dict[str, OutputStats]:
        return {o["name"]: OutputStats(o["name"], o) for o in self.raw["outputs"]}

    def __getitem__(self, name: str) -> OutputStats:
        try:
            return self.outputs[name]
        except KeyError:
            raise KeyError(f"no output '{name}'; outputs: {', '.join(self.outputs)}") from None

    @property
    def warnings(self) -> List[str]:
        return self.raw.get("warnings", [])

    @property
    def attribution(self) -> List[str]:
        """Source attribution of every fetch-backed data entry (``name: attribution (licence), fetched …``)."""
        return self.raw.get("attribution", [])

    @property
    def forecasts(self) -> List[dict]:
        """Forecasts behind ``from_forecast`` assumptions: method, history length and, with
        ``validation: {kind: rolling_windows}``, backtest interval coverage (``calibration``) and,
        with ``holdout`` or ``rolling_windows``, coverage of the sum and mean over each backtest
        window (``aggregate_coverage``)."""
        return self.raw.get("forecasts", [])

    @property
    def receipt(self) -> dict:
        return self.raw["receipt"]

    def values(self, name: Optional[str] = None) -> Union[List[float], Dict[str, List[float]]]:
        """Per-trial values (re-simulated with the same seed, so they match these statistics)."""
        if self._values is None:
            args = dict(self._args, seed=self.receipt["seed"], trials=self.receipt["trials_run"])
            args = self._model._args(**args)
            passphrase = args.pop("passphrase", None)
            self._values = json.loads(_native.trial_values(json.dumps(args), passphrase))
        return self._values if name is None else self._values[name]

    def to_pandas(self):
        """Trials as a pandas DataFrame (one column per output and assumption)."""
        import pandas as pd  # optional dependency

        return pd.DataFrame(self.values())

    def __repr__(self) -> str:
        r = self.receipt
        return f"<Result {r['trials_run']} trials, seed {r['seed']}: {list(self.outputs.values())}>"


class Model:
    """An 8ball model (``.8ball.yaml``). Build from text, a dict, a file or a template."""

    def __init__(self, text: str, path: Optional[str] = None, base_dir: Optional[str] = None,
                 passphrase: Optional[str] = None):
        self.text = text
        self.path = path
        self.base_dir = base_dir
        self._passphrase = passphrase

    @classmethod
    def from_yaml(cls, text: str, base_dir: Optional[str] = None) -> "Model":
        return cls(text, base_dir=base_dir)

    @classmethod
    def from_dict(cls, model: dict, base_dir: Optional[str] = None) -> "Model":
        return cls(json.dumps(model), base_dir=base_dir)

    @classmethod
    def load(cls, path: Union[str, os.PathLike], passphrase: Optional[str] = None) -> "Model":
        """Load a model file. Encrypted ``.age`` files are decrypted in memory with ``passphrase``
        (default: ``EIGHTBALL_PASSPHRASE``, then the OS keychain), which is also used for the
        encrypted data files the model references and when saving to a ``.age`` path."""
        path = os.fspath(path)
        if path.lower().endswith(".age"):
            return cls(_native.read_text(path, passphrase), path=path, passphrase=passphrase)
        with open(path, encoding="utf-8") as f:
            return cls(f.read(), path=path, passphrase=passphrase)

    @classmethod
    def from_template(cls, template_id: str, write_to: Optional[str] = None) -> "Model":
        """A bundled example; ``write_to`` also writes it (and its data files) to a folder."""
        t = call("get_template", id=template_id, write_to=write_to)
        return cls.load(t["path"]) if "path" in t else cls(t["yaml"])

    def _args(self, **extra: Any) -> dict:
        a: Dict[str, Any] = {"model": self.text}
        if self.path:
            a["base_dir"] = os.path.dirname(os.path.abspath(self.path))
        if self.base_dir:
            a["base_dir"] = os.fspath(self.base_dir)
        if self._passphrase:
            a["passphrase"] = self._passphrase
        a.update({k: v for k, v in extra.items() if v is not None})
        return a

    def save(self, path: Union[str, os.PathLike]) -> None:
        """Write the model; a ``.age`` path is written encrypted."""
        path = os.fspath(path)
        if path.lower().endswith(".age"):
            _native.write_text(path, self.text, self._passphrase)
        else:
            with open(path, "w", encoding="utf-8") as f:
                f.write(self.text)
        self.path = path

    def validate(self) -> List[dict]:
        """All problems (errors and warnings); empty when the model is clean."""
        return call("validate_model", **self._args())["diagnostics"]

    @property
    def ok(self) -> bool:
        return call("validate_model", **self._args())["ok"]

    def run(
        self,
        trials: Optional[int] = None,
        seed: Optional[int] = None,
        sampling: Optional[str] = None,
        decisions: Optional[Dict[str, float]] = None,
        scenario: Optional[str] = None,
    ) -> Result:
        """Monte Carlo simulation. ``sampling``: monte_carlo, latin_hypercube or sobol.
        ``scenario`` runs that scenario of the model's ``scenarios`` section instead of the base."""
        args = dict(trials=trials, seed=seed, sampling=sampling, decisions=decisions, scenario=scenario)
        return Result(call("run_simulation", **self._args(**args)), self, args)

    def scenarios(self, trials: Optional[int] = None, seed: Optional[int] = None,
                  sampling: Optional[str] = None, decisions: Optional[Dict[str, float]] = None) -> dict:
        """Run the base model and every scenario with common random numbers (one seed, trials and
        sampling), as ``8ball scenarios``. Returns ``seed``, ``trials``, ``sampling``, ``scenarios``
        (base first: ``name``, ``description``, ``overrides`` in words) and ``comparison`` as
        :func:`compare` returns it, the base being the baseline."""
        return call("run_scenarios", **self._args(trials=trials, seed=seed, sampling=sampling, decisions=decisions))

    def tornado(self) -> dict:
        """One-at-a-time sensitivity (P10 → P90 swing of each output per assumption)."""
        return call("sensitivity", **self._args(method="tornado"))

    def sobol(self, samples: int = 4096) -> dict:
        """Variance-based sensitivity: first-order and total Sobol indices."""
        return call("sensitivity", **self._args(method="sobol", samples=samples))

    def optimize(
        self,
        algorithm: Optional[str] = None,
        max_candidates: Optional[int] = None,
        trials: Optional[int] = None,
        seed: Optional[int] = None,
        apply_to: Optional[str] = None,
        islands: Optional[int] = None,
    ) -> dict:
        """Optimize decisions (``best`` for one objective, ``pareto`` for several). ``islands`` runs
        that many CMA-ES populations in parallel; ``max_candidates`` is their total."""
        return call("optimize", **self._args(algorithm=algorithm, max_candidates=max_candidates, trials=trials, seed=seed,
                                             apply_to=apply_to, islands=islands))

    def frontier(self, points: int = 10, max_candidates: Optional[int] = None,
                 trials: Optional[int] = None, seed: Optional[int] = None,
                 islands: Optional[int] = None) -> dict:
        """Efficient frontier: optimize the first objective under evenly spaced bounds on the second
        (the second objective, or the first requirement's statistic). ``max_candidates`` is per point."""
        return call("efficient_frontier", **self._args(points=points, max_candidates=max_candidates,
                                                        trials=trials, seed=seed, islands=islands))

    def discover(self, output: str, below: Optional[float] = None, above: Optional[float] = None,
                 min_coverage: float = 0.5, trials: Optional[int] = None, seed: Optional[int] = None) -> dict:
        """Scenario discovery (PRIM): assumption ranges where ``output`` is below/above a threshold."""
        return call("scenario_discovery", **self._args(output=output, below=below, above=above,
                                                        min_coverage=min_coverage, trials=trials, seed=seed))

    def bootstrap(self, output: str, method: str = "resample", samples: int = 200, confidence: float = 0.95,
                  trials: Optional[int] = None, seed: Optional[int] = None) -> dict:
        """Standard errors and confidence intervals of an output's statistics."""
        return call("bootstrap", **self._args(output=output, method=method, samples=samples,
                                               confidence=confidence, trials=trials, seed=seed))

    def decision_table(self, variables: Sequence[str], output: str, stat: str = "mean", points: int = 5,
                       minimize: bool = False, p: Optional[float] = None, threshold: Optional[float] = None,
                       trials: Optional[int] = None, seed: Optional[int] = None) -> dict:
        """An output statistic over a grid of one or two decision variables (common random numbers)."""
        return call("decision_table", **self._args(variables=list(variables), output=output, stat=stat,
                                                    points=points, minimize=minimize, p=p, threshold=threshold,
                                                    trials=trials, seed=seed))

    def simulate_2d(self, uncertain: Sequence[str], outer: int = 50, inner: int = 1000,
                    seed: Optional[int] = None, include_samples: bool = False) -> dict:
        """Two-dimensional simulation: fix ``uncertain`` assumptions per outer draw, simulate the rest."""
        return call("two_dimensional_simulation", **self._args(uncertain=list(uncertain), outer=outer, inner=inner,
                                                                seed=seed, include_samples=include_samples))

    def value_of_information(self, output: str, minimize: bool = False, levels: Optional[int] = None,
                             trials: Optional[int] = None, seed: Optional[int] = None) -> dict:
        """EVPI and per-assumption EVPPI for choosing among the model's decision alternatives."""
        return call("value_of_information", **self._args(output=output, minimize=minimize, levels=levels,
                                                          trials=trials, seed=seed))

    def decision_tree(self, trials: Optional[int] = None, seed: Optional[int] = None) -> dict:
        """Roll back the model's ``decision_tree``: root ``value``, ``policy``, every node's value and
        probability on the optimal path, break-even probabilities (``sensitivity``) and ``evpi``.
        Payoffs or probabilities that read model values are simulated (``trials``, ``seed``)."""
        return call("decision_tree", **self._args(trials=trials, seed=seed))

    def refresh_data(self, names: Optional[Sequence[str]] = None) -> List[dict]:
        """Fetch the ``fetch:`` request of data entries (default: all that have one) and rewrite
        their snapshot files and ``<source>.meta.json``. The only method that fetches: runs read
        the snapshots. Needs a saved model (``path``) or ``base_dir``."""
        return call("refresh_data", **self._args(names=list(names) if names else None))["refreshed"]

    def preview_data(self, entry: str, steps: Optional[Sequence[dict]] = None, rows: Optional[int] = None) -> dict:
        """The data entry ``entry`` as a run reads it, after its ``prepare:`` steps (or ``steps``
        instead), as ``8ball data preview``: ``columns``, ``rows`` (all, or the first ``rows``),
        ``total_rows`` and ``steps`` (rows in → out per step). Needs a saved model or ``base_dir``."""
        return call("prepare_data", **self._args(entry=entry, steps=list(steps) if steps is not None else None,
                                                 rows=rows))

    def report(self, output: Optional[Union[str, os.PathLike]] = None, trials: Optional[int] = None,
               seed: Optional[int] = None, *, pdf: Optional[Union[str, os.PathLike]] = None,
               xlsx: Optional[Union[str, os.PathLike]] = None, scenario: Optional[str] = None,
               scenarios: bool = False) -> str:
        """Simulate once and write a self-contained HTML report (``output``), the same report as a
        PDF (``pdf``: vector charts, embedded font) and/or an Excel workbook (``xlsx``: inputs,
        assumptions, statistics, percentiles 1-99, sensitivity, native charts); returns the first
        path written. ``scenario`` reports on one scenario; ``scenarios=True`` writes the scenario
        comparison report of the base and every scenario (``pdf`` and/or ``xlsx``)."""
        return call("write_report", **self._args(output=output, pdf=pdf, xlsx=xlsx, trials=trials, seed=seed,
                                                 scenario=scenario, scenarios=scenarios or None))["written"]

    def __repr__(self) -> str:
        first = next((l for l in self.text.splitlines() if l.startswith("name:")), "name: ?")
        return f"<Model {first[5:].strip()}>"


def forecast(
    data: Union[Sequence[Optional[float]], str, os.PathLike],
    horizon: int = 12,
    *,
    labels: Optional[Sequence[str]] = None,
    id: Optional[str] = None,
    value: Optional[str] = None,
    time: Optional[str] = None,
    sheet: Optional[str] = None,
    holdout: Optional[int] = None,
    backtest_length: Optional[int] = None,
    stride: Optional[int] = None,
    measure: Optional[str] = None,
    methods: Optional[Iterable[str]] = None,
    regressors: Optional[Iterable[dict]] = None,
    events: Optional[Iterable[dict]] = None,
    events_from: Union[None, str, os.PathLike, Iterable[Union[str, os.PathLike]]] = None,
    chronos_model: Optional[str] = None,
    resample: Optional[dict] = None,
    arima_search: Optional[str] = None,
) -> dict:
    """Forecast values, a pandas Series, or a data file.

    Pass ``id="store"`` for long-format panel files (one row per series and period).
    Returns ``summary`` (pooled WAPE, best-method counts, failed count) and ``series``
    (per-id forecasts/intervals or an error). Regressors/events are not yet supported
    for panels. Without ``id``, the existing single-series result shape is unchanged.

    ``backtest_length=N, stride=1`` refits on expanding raw-history prefixes over the last
    N periods and scores each lead up to ``horizon`` (final windows truncate). Mutually
    exclusive with ``holdout``. ``backtest`` returns fold metadata and pooled/per-horizon
    errors, not all historical predictions. Events, regressors and TSFMs are unsupported
    with expanding windows. With enough windows (10 per lead) intervals become
    split-conformal; ``calibration`` reports out-of-sample 80%/95% coverage of model and
    conformal intervals, and ``learned_ensemble`` reports per-lead weights and whether the
    ensemble beat the best single method and equal weights on later folds.

    ``events_from`` names data file(s) of event dates (e.g. written by
    ``fetch("holidays", ...)``): each dated row is an occurrence of one event named after the
    file, in the period that contains the date (daily data: that date); dates outside the
    history and horizon are ignored.

    ``methods=["regression_arima"]`` with ``regressors=[{"column": "price"}]`` (optional
    ``"lag"``) fits the regressors with seasonal ARIMA errors of automatically chosen order
    (never automatic, not for panels): the result gains ``regression_arima`` with the error
    model (``arima``), the coefficients (``value``, ``std_error``, ``t`` = z, ``p``) and how
    each regressor's future values were forecast (``inputs``). Rolling-window backtests accept
    regressors only in this case.

    ``measure`` is one of rmse, mad, mape, mase, crps, wape, smape. Non-negative
    intermittent/lumpy series also try Croston, SBA and TSB (see ``demand``).
    ``quality`` lists pre-fit data findings.

    ``chronos_model`` picks the foundation model behind ``methods=["chronos_bolt"]``:
    ``"chronos-bolt-tiny"`` (default, ~35 MB), ``"chronos-bolt-small"`` (~191 MB download) or
    ``"chronos-2-small"`` (~114 MB, horizon at most 672). Chronos-2 takes ``regressors`` as
    known-future covariates: the file rows after the last target value must give their values
    for the whole horizon.

    ``resample={"to": "monthly", "how": "sum"}`` first downsamples the dated series (and
    regressor columns) to calendar periods, like a model data entry's ``resample:`` (``to``:
    daily, weekly, monthly, quarterly, yearly; ``how``: sum, mean, last, first, max, min;
    optional ``week_end``: mon … sun, default sun). Weeks are labelled by their last day
    (pandas ``'W-SUN'``), months, quarters and years by their first day (``'MS'``, ``'QS'``,
    ``'YS'``); periods without values are missing (pandas ``sum(min_count=1)``). Upsampling
    is refused; not for panels.

    ``arima_search="fast"`` refits only the CSS-best automatic ARIMA candidate by exact
    maximum likelihood instead of the best two (default ``"exact"``): faster, but the chosen
    order can differ. Panels then report ``summary["arima_search_check"]`` — how many of up to
    20 sampled series get a different order from the exact search.
    """
    if id is not None and not isinstance(data, (str, os.PathLike)):
        raise ValueError("panel forecasting requires a data file path")
    if isinstance(data, (str, os.PathLike)):
        src: Dict[str, Any] = {"file": os.fspath(data), "value": value, "time": time, "sheet": sheet}
    else:
        if labels is None and hasattr(data, "index") and not callable(data.index):
            labels = [str(i) for i in data.index]  # pandas Series
        vals = [None if v is None or v != v else float(v) for v in data]
        src = {"values": vals, "labels": list(labels) if labels is not None else None}
    return call(
        "forecast_data",
        **src,
        id=id,
        horizon=horizon,
        holdout=holdout,
        backtest_length=backtest_length,
        stride=stride,
        measure=measure,
        methods=list(methods) if methods else None,
        regressors=list(regressors) if regressors else None,
        events=list(events) if events else None,
        events_from=(
            [os.fspath(events_from)]
            if isinstance(events_from, (str, os.PathLike))
            else [os.fspath(f) for f in events_from] if events_from else None
        ),
        chronos_model=chronos_model,
        resample=resample,
        arima_search=arima_search,
    )


def forecast_hierarchy(
    file: Union[str, os.PathLike],
    *,
    id: Optional[str] = None,
    hierarchy: Union[None, str, os.PathLike, Iterable[dict]] = None,
    keys: Optional[Sequence[str]] = None,
    crossed: bool = False,
    horizon: int = 12,
    method: str = "mint_shrink",
    paths: int = 1000,
    include_paths: bool = False,
    non_negative: bool = False,
    **options: Any,
) -> dict:
    """Forecast every level of a hierarchy from leaf data and reconcile with joint paths.

    Give ``id`` plus ``hierarchy`` (edges ``[{parent, child}]`` or a JSON/CSV file), or
    ``keys`` (columns identifying a leaf; ``crossed=True`` for grouped totals). Aggregates are
    sums of leaf histories; joint paths resample residuals at the same dates for every node.
    Extra ``options`` are passed through (``value``, ``time``, ``measure``, ``methods``,
    ``backtest_length``, ``stride``, ``interval``, ``seed``, ``level``).
    ``non_negative=True`` keeps every reconciled forecast and path ≥ 0 (see ``reconcile``).
    """
    if isinstance(hierarchy, os.PathLike):
        hierarchy = os.fspath(hierarchy)
    elif hierarchy is not None and not isinstance(hierarchy, str):
        hierarchy = list(hierarchy)
    return call(
        "forecast_hierarchy",
        file=file,
        id=id,
        hierarchy=hierarchy,
        keys=list(keys) if keys else None,
        crossed=crossed if keys else None,
        horizon=horizon,
        method=method,
        paths=paths,
        include_paths=include_paths,
        non_negative=non_negative or None,
        **options,
    )


def reconcile(
    series: Iterable[dict],
    hierarchy: Iterable[dict],
    interval: float = 0.95,
    method: str = "bottom_up",
    level: Optional[int] = None,
    non_negative: bool = False,
) -> dict:
    """Coherent forecasts from records ``{id, labels, forecast, paths?, residuals?}`` and
    parent/child edges ``{parent, child}``. ``bottom_up`` needs every leaf exactly once and
    no parents; ``top_down``, ``middle_out`` (with ``level``), ``ols``, ``wls_struct``,
    ``wls_var`` and ``mint_shrink`` need a base forecast for every node (the last two also
    need in-sample ``residuals``). Future labels must match exactly.

    Optional ``paths`` are joint scenario rows aligned across all leaves: row k must
    represent the same scenario everywhere. This function does not infer dependence or
    pair marginal quantiles. With no paths it returns point totals only, no intervals.

    ``non_negative=True`` keeps every reconciled forecast and path ≥ 0 and coherent: projection
    methods solve their weighted least-squares problem with leaves ≥ 0 (Wickramasuriya,
    Turlach & Hyndman, 2020); bottom-up, top-down and middle-out set negative leaves to zero.
    """
    return call(
        "reconcile_forecasts",
        series=list(series),
        hierarchy=list(hierarchy),
        interval=interval,
        method=method,
        level=level,
        non_negative=non_negative or None,
    )


def classify(
    file: Union[str, os.PathLike],
    id: str,
    *,
    value: Optional[str] = None,
    time: Optional[str] = None,
    sheet: Optional[str] = None,
    a: float = 0.8,
    b: float = 0.95,
    x: float = 0.5,
    y: float = 1.0,
) -> List[dict]:
    """ABC/XYZ classes (and Syntetos–Boylan demand class) for items in a long-format file."""
    return call("classify_items", file=file, id=id, value=value, time=time, sheet=sheet, a=a, b=b, x=x, y=y)


def prepare(
    path: Union[str, os.PathLike],
    steps: Sequence[dict],
    rows: Optional[int] = None,
    *,
    sheet: Optional[str] = None,
) -> dict:
    """Run data preparation steps (as a model data entry's ``prepare:``) on a data file.

    ``steps`` is a list like ``[{"filter": {"column": "region", "equals": "West"}},
    {"aggregate": {"by": ["month"], "columns": {"units": {"column": "units", "how": "sum"}}}}]``.
    Returns ``columns``, ``rows`` (all, or the first ``rows``), ``total_rows`` and ``steps``
    (rows in → out per step). The file is not changed."""
    return call("prepare_data", file=path, steps=list(steps), rows=rows, sheet=sheet)


def resample(
    path: Union[str, os.PathLike],
    to: str,
    how: str,
    *,
    time: Optional[str] = None,
    value: Optional[str] = None,
    sheet: Optional[str] = None,
    week_end: Optional[str] = None,
) -> dict:
    """Downsample a dated series of a data file to calendar periods, as ``8ball data resample`` and
    a data entry's ``resample:``: ``to`` is daily, weekly, monthly, quarterly or yearly, ``how`` sum,
    mean, last, first, max or min. Weeks are labelled by their last day (``week_end``, default
    ``"sun"``), months, quarters and years by their first day. Returns ``name``, ``time``,
    ``labels``, ``values`` (``None`` for periods without values) and ``frequency``."""
    return call("resample_data", file=path, to=to, how=how, time=time, value=value, sheet=sheet, week_end=week_end)


def compare(
    *runs: Union["Result", dict, str, os.PathLike],
    model: Optional[Union[str, os.PathLike]] = None,
    labels: Optional[Sequence[str]] = None,
) -> dict:
    """Compare two or more runs side by side, as ``8ball compare``; the first is the baseline.

    A run is a :class:`Result`, a result dict, a result JSON file (``8ball run --json`` output,
    ``run --out``'s ``results.json`` or its folder) or, with ``model`` (a model file), a history
    entry id or branch. Returns ``runs`` and, per output, ``stats`` (mean, median, std, p5, p95,
    certainty) with ``values``, ``deltas`` from the baseline, ``delta_std_errors`` and
    ``beyond_error``: whether the difference exceeds Monte Carlo error (|Δ| > 1.96 standard
    errors; ``None`` where not tested, always for median, P5 and P95)."""
    items = [r.raw if isinstance(r, Result) else os.fspath(r) if isinstance(r, os.PathLike) else r for r in runs]
    return call("compare_runs", runs=items, model_path=model, labels=list(labels) if labels else None)


def diff(old: Union["Model", str, os.PathLike], new: Union["Model", str, os.PathLike]) -> dict:
    """What changed between two models, as ``8ball diff --json``: ``counts`` (added, removed,
    changed) and ``changes`` with ``path``, ``kind``, ``section``, ``name``, ``summary`` (the
    change in a sentence) and ``detail``. Each side is a :class:`Model`, a model file or model text."""
    def side(which: str, m: Union["Model", str, os.PathLike]) -> dict:
        if isinstance(m, Model):
            return {f"{which}_model": m.text}
        m = os.fspath(m)
        return {f"{which}_path": m} if "\n" not in m and os.path.exists(m) else {f"{which}_model": m}
    return call("diff_models", **side("old", old), **side("new", new))


def fetch(source: str, output: Union[str, os.PathLike], **request: Any) -> dict:
    """Download a public series to CSV: ``fetch("fred", "gdp.csv", series="GDP")``,
    ``fetch("world_bank", "x.csv", country="US", indicator="NY.GDP.MKTP.CD")``,
    ``fetch("edgar", "rev.csv", company="AAPL", concept="Revenues")``, alpha_vantage, polygon, tiingo.

    Statistics agencies (one series per request; dates are period starts):
    ``fetch("sdmx", "fx.csv", agency="ecb", flow="EXR", key="D.USD.EUR.SP00.A", start="2024-01")``
    (agency ecb, eurostat, imf or bis; OECD is not supported),
    ``fetch("bls", "cpi.csv", series="CUUR0000SA0", start_year=2000)`` (``BLS_API_KEY`` optional),
    ``fetch("treasury", "bills.csv", dataset="v2/accounting/od/avg_interest_rates",
    field="avg_interest_rate_amt", filter="security_desc:eq:Treasury Bills")``.

    FX and calendars: ``fetch("fx", "eurusd.csv", base="EUR", quote="USD", **{"from": "2024-01-01",
    "to": "2024-03-31"})`` (ECB reference rates via Frankfurter),
    ``fetch("holidays", "us.csv", country="US", from_year=2023, to_year=2026)`` (Nager.Date;
    ``provider="govuk", region="scotland"`` for gov.uk), and as-published FRED values:
    ``fetch("fred", "gdp_2019.csv", series="GDPC1", vintage="2019-12-31")`` (ALFRED).
    Weather, energy and web data (dates ``YYYY-MM-DD``):
    ``fetch("nasa_power", "t.csv", lat=51.5, lon=-0.1, parameter="T2M", start="2024-01-01",
    end="2024-12-31")`` (``temporal="monthly"`` optional),
    ``fetch("open_meteo", "t.csv", lat=51.5, lon=-0.1, variable="temperature_2m_mean",
    start="2024-01-01", end="2024-12-31")`` (``kind="forecast"`` optional; the free tier is
    non-commercial, ``OPEN_METEO_API_KEY`` for commercial use),
    ``fetch("eia", "price.csv", route="electricity/retail-sales", frequency="monthly",
    facets={"stateid": "CO", "sectorid": "RES"}, data_column="price")`` (``EIA_API_KEY``;
    facets must leave one series), ``fetch("gb_carbon", "co2.csv", **{"from": "2024-01-01",
    "to": "2024-01-31"})`` (``from`` is a Python keyword),
    ``fetch("pageviews", "views.csv", article="Monte Carlo method", **{"from": "2024-01-01",
    "to": "2024-01-31"})``, and any CSV/JSON file at an https URL without credentials (you are
    responsible for its terms): ``fetch("url", "co2.csv",
    url="https://ourworldindata.org/grapher/co2-emissions-per-capita.csv?country=~GBR",
    format="csv", time="year", value="emissions_total_per_capita")`` (JSON: ``format="json"``,
    ``json_path="data.items[*]"``).

    For monitoring data: ``fetch("prometheus", "metrics.csv", endpoint="http://localhost:8428",
    query="up", start=1704067200, end=1704067620, step=60)``. This writes long-format
    ``id,timestamp,value`` query evaluations. Use the returned ``id_column`` and
    ``time_column`` to forecast a panel; resample missing periods first. Optional
    ``bearer_token_env`` names an environment/keychain credential, never an inline token.
    """
    return call("fetch_data", request=dict(request, source=source), output=os.fspath(output))


def fit(values: Iterable[float], rank_by: Optional[str] = None) -> List[dict]:
    """Rank distributions for observed values; each fit has a ready-to-use ``dist``."""
    return call("fit_distribution", values=[float(v) for v in values], rank_by=rank_by)["fits"]


def test(
    file: Union[str, os.PathLike],
    kind: str,
    value: str,
    *,
    group: Optional[str] = None,
    value2: Optional[str] = None,
    mu: float = 0.0,
    equal_var: bool = False,
    alternative: str = "two_sided",
    p_adjust: str = "holm",
    sheet: Optional[str] = None,
) -> dict:
    """Hypothesis test on columns of a data file.

    ``kind``: t (Welch; ``equal_var=True`` for Student), paired_t, one_sample_t, mann_whitney,
    wilcoxon, anova, kruskal, tukey (ANOVA with Tukey HSD pairs), dunn (Kruskal-Wallis with
    Dunn's pairs, ``p_adjust`` holm or bonferroni), chi_square, pearson, spearman or kendall.
    Groups come from ``group``; paired tests and correlations use ``value`` and ``value2``.
    ``alternative``: two_sided, less or greater (t-tests, rank tests, correlations). Returns the
    statistic, df, p_value, effect size, n per sample, rows dropped as ``missing``, assumption
    ``checks`` (information only), ``pairwise`` comparisons (tukey, dunn) and a plain-language
    ``interpretation``.

    >>> eb.test("trial.csv", "t", "score", group="arm")["p_value"]
    """
    return call("statistical_test", file=file, kind=kind, value=value, group=group, value2=value2,
                mu=mu, equal_var=equal_var, alternative=alternative, p_adjust=p_adjust, sheet=sheet)


def regress(
    file: Union[str, os.PathLike],
    y: str,
    x: Union[str, Sequence[str]],
    *,
    logistic: bool = False,
    reference: Optional[Dict[str, str]] = None,
    sheet: Optional[str] = None,
) -> dict:
    """Linear (least squares) or binary logistic regression of column ``y`` on columns ``x``.

    Text columns are categorical, coded against a reference level (default: the first in
    sorted order; ``reference={"region": "north"}``, which also makes a numeric column
    categorical). Rows with a missing value are dropped. Returns ``coefficients`` (estimate,
    std_error, statistic, p_value, ci_low/ci_high; odds ratios when logistic), R², adjusted R²,
    the F test and residual ``checks`` (linear) or log-likelihood, McFadden ``pseudo_r2`` and the
    likelihood-ratio test (logistic), and a plain-language ``interpretation``.

    >>> eb.regress("sales.csv", "revenue", ["price", "region"])["r2"]
    """
    return call("regression", file=file, y=y, x=[x] if isinstance(x, str) else list(x),
                logistic=logistic, reference=reference, sheet=sheet)



def estimate_elasticity(
    file: Union[str, os.PathLike],
    units: str,
    price: str,
    *,
    promotion: Optional[str] = None,
    depth: Optional[str] = None,
    time: Optional[str] = None,
    seasonality: str = "none",
    holidays: Optional[Union[str, os.PathLike]] = None,
    sheet: Optional[str] = None,
) -> dict:
    """Price elasticity from a sales history (one row per period, in time order).

    OLS of ln(units) on ln(price) (the ``elasticity``, term ``log_price``) plus the optional
    ``promotion`` flag (non-zero = promoted), ``depth`` column, ``seasonality`` dummies ("month"
    or "week", ISO week) and a ``holiday`` term for periods containing a date of the ``holidays``
    file. Units and prices must be positive. Returns ``elasticity`` (estimate, std_error,
    p_value, ci_low/ci_high), the whole ``regression`` and a plain-language ``interpretation``.

    >>> eb.estimate_elasticity("sales.csv", "units", "price", promotion="promo")["elasticity"]["estimate"]
    """
    return call("estimate_elasticity", file=file, units=units, price=price, promotion=promotion,
                depth=depth, time=time, seasonality=seasonality, holidays=holidays, sheet=sheet)


def estimate_lift(
    file: Union[str, os.PathLike],
    units: str,
    promotion: str,
    *,
    time: Optional[str] = None,
    seasonality: str = "none",
    holidays: Optional[Union[str, os.PathLike]] = None,
    trend: bool = True,
    dip_periods: int = 0,
    sheet: Optional[str] = None,
) -> dict:
    """Promotion lift against a regression baseline (trend, seasonality, holidays) fitted to
    the periods that are neither promoted nor within ``dip_periods`` after a promotion.

    Returns every promotion (``lift`` = units / baseline − 1, post-promotion ``dip``),
    ``average_lift`` and ``average_dip`` with 95% t intervals over promotions, the ``baseline``
    regression and an ``interpretation``. Needs at least 2 promotions.

    >>> eb.estimate_lift("sales.csv", "units", "promo", seasonality="month", dip_periods=2)["average_lift"]
    """
    return call("estimate_lift", file=file, units=units, promotion=promotion, time=time,
                seasonality=seasonality, holidays=holidays, trend=trend, dip_periods=dip_periods,
                sheet=sheet)

def import_excel(
    path: Union[str, os.PathLike],
    outputs: Optional[Sequence[str]] = None,
    sheet: Optional[str] = None,
    uncertain: Optional[Iterable[dict]] = None,
    output_model: Union[None, str, os.PathLike] = None,
    overwrite: bool = False,
    iterate: bool = False,
    ref_as_missing: bool = False,
) -> Tuple[Model, dict]:
    """Turn a spreadsheet model (.xlsx, .xlsm, .xls, .ods) into a model, as ``8ball import-excel``.

    Returns the model and the conversion report: ``summary`` (counts of converted, approximated,
    folded, presentation, refused and not imported formula cells), ``cells`` (every cell not
    converted exactly, with its formula, status and reason) and ``names`` (cell → node).
    ``outputs`` are cells like ``"Model!C9"`` (default: the formula cells on ``sheet``, else the
    first sheet, that no other formula reads). ``uncertain`` turns imported inputs into
    assumptions under your names (sampling streams are keyed by name)::

        m, report = eb.import_excel("futura.xlsx", uncertain=[
            {"cell": "Model!C7", "name": "operating_costs", "dist": {"type": "normal", "mean": 15000, "sd": 1000}},
        ])

    ``output_model`` also writes the model and ``<model stem>.import.json`` next to it; existing
    files are kept unless ``overwrite=True``. ``iterate=True`` imports circular references as
    formulas solved by iteration (the workbook's iteration settings); otherwise they are refused.
    ``ref_as_missing=True`` imports ``#REF!`` (a literal or a lookup table argument) as NaN,
    reported approximated; otherwise it is refused with its dependents.
    """
    r = call(
        "import_excel",
        path=path,
        outputs=list(outputs) if outputs else None,
        sheet=sheet,
        uncertain=list(uncertain) if uncertain else None,
        output_model=output_model,
        overwrite=overwrite or None,
        iterate=iterate or None,
        ref_as_missing=ref_as_missing or None,
    )
    if "model_path" in r:
        return Model.load(r["model_path"]), r["report"]
    return Model(r["model"]), r["report"]
