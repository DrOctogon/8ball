import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { open, save } from "@tauri-apps/plugin-dialog";
import {
  api,
  errorText,
  hasEngine,
  isBridge,
  isTauri,
  type Histogram,
  type Model,
  type Sampling,
  type ShareInfo,
  type SimResult,
  type Template,
  type Validation,
} from "./api";
import { CodeEditor } from "./components/CodeEditor";
import { DistEditor } from "./components/DistEditor";
import { ModelSheet } from "./components/ModelSheet";
import { Results } from "./components/Results";
import { CommandPalette, type Command } from "./components/CommandPalette";
import { ChartsView } from "./components/ChartsView";
import { HistoryPanel } from "./components/HistoryPanel";
import { TornadoView } from "./components/TornadoView";
import { TimeSeriesView } from "./components/TimeSeriesView";
import { OptimizeView } from "./components/OptimizeView";
import { PanelView } from "./components/PanelView";
import { ClassifyView } from "./components/ClassifyView";
import { WhatIfView } from "./components/WhatIfView";
import { AssistantPanel } from "./components/AssistantPanel";
import "./App.css";

const BLANK = `schema: 8ball/v0
name: Untitled model
inputs:
  price: 10
assumptions:
  units:
    dist: { type: triangular, min: 800, mode: 1000, max: 1500 }
formulas:
  revenue: price * units
outputs:
  revenue: {}
`;

function useDebounced<T>(value: T, ms: number): T {
  const [v, setV] = useState(value);
  useEffect(() => {
    const t = setTimeout(() => setV(value), ms);
    return () => clearTimeout(t);
  }, [value, ms]);
  return v;
}

export default function App() {
  const [templates, setTemplates] = useState<Template[]>([]);
  // Empty until the first template loads, so the UI never flashes a different model.
  const [text, setText] = useState("");
  const [path, setPath] = useState<string | null>(null);
  const [savedText, setSavedText] = useState("");
  const [view, setView] = useState<"sheet" | "code">("sheet");
  const [validation, setValidation] = useState<Validation | null>(null);
  const [lastGoodModel, setLastGoodModel] = useState<Model | null>(null);
  const [editing, setEditing] = useState<string | null>(null);
  const [selected, setSelected] = useState<string | null>(null);

  const [trials, setTrials] = useState("");
  const [sampling, setSampling] = useState<Sampling | "">("");
  const [seed, setSeed] = useState("");
  const [running, setRunning] = useState(false);
  const [progress, setProgress] = useState<{ done: number; total: number } | null>(null);
  const [result, setResult] = useState<SimResult | null>(null);
  const [histograms, setHistograms] = useState<Record<string, Histogram>>({});
  const [error, setError] = useState<string | null>(null);
  const [palette, setPalette] = useState(false);
  const [assistant, setAssistant] = useState(false);
  const [ready, setReady] = useState(false);
  const [rightView, setRightView] = useState<"forecast" | "charts" | "tornado" | "timeseries" | "panel" | "classify" | "optimize" | "whatif" | "history">("forecast");
  const [historyVersion, setHistoryVersion] = useState(0);
  const passphraseAnswer = useRef<Promise<string | null> | null>(null);
  const passphraseVersion = useRef(0);
  const [sharing, setSharing] = useState<ShareInfo | null>(null);
  const [following, setFollowing] = useState<{ url: string; code: string; host: string } | null>(null);
  const [followError, setFollowError] = useState<string | null>(null);
  const followedSha = useRef("");
  const [followAsk, setFollowAsk] = useState<{ error: string | null } | null>(null);
  const [passphraseAsk, setPassphraseAsk] = useState<{ file: string; message: string; answer: (p: string | null) => void } | null>(null);

  const debounced = useDebounced(text, 150);
  const model = validation?.model ?? lastGoodModel;
  const dirty = text !== savedText;

  /** Run a file operation; for an encrypted (.age) file that needs a passphrase, ask and retry. */
  const withPassphrase = async <T,>(file: string, op: () => Promise<T>): Promise<T> => {
    for (;;) {
      const version = passphraseVersion.current;
      try {
        return await op();
      } catch (e) {
        const message = errorText(e);
        if (!/\.age$/i.test(file) || !/passphrase/i.test(message)) throw e;
        // Another operation got a new passphrase while this one ran: just retry.
        if (version !== passphraseVersion.current) continue;
        // Concurrent operations share one dialog.
        passphraseAnswer.current ??= new Promise<string | null>((answer) => setPassphraseAsk({ file, message, answer }))
          .then(async (p) => {
            if (p !== null) {
              passphraseVersion.current += 1;
              await api.setPassphrase(p);
            }
            return p;
          })
          .finally(() => {
            passphraseAnswer.current = null;
            setPassphraseAsk(null);
          });
        if ((await passphraseAnswer.current) === null) throw e;
      }
    }
  };

  useEffect(() => {
    if (!hasEngine) return;
    // Dev bridge only: ?path=/abs/model.8ball.yaml opens a file (the browser has no file dialog).
    const devPath = isBridge ? new URLSearchParams(location.search).get("path") : null;
    api.templates().then(
      async (t) => {
        setTemplates(t);
        let start = t[0]?.text ?? BLANK;
        if (devPath) {
          start = await withPassphrase(devPath, () => api.readText(devPath)).catch(() => start);
          setPath(devPath);
        }
        setText(start);
        setSavedText(start);
        setReady(true);
      },
      () => {
        setText(BLANK);
        setSavedText(BLANK);
        setReady(true);
      },
    );
  }, []);

  useEffect(() => {
    if (!hasEngine || debounced === "") return;
    api.validate(debounced).then((v) => {
      setValidation(v);
      if (v.model) setLastGoodModel(v.model);
    });
  }, [debounced]);

  // Live histograms while a run streams.
  useEffect(() => {
    if (!isTauri) return;
    const un = api.onProgress((p) => {
      setProgress({ done: p.trials_done, total: p.trials_total });
      setHistograms(Object.fromEntries(p.histograms.map((h) => [h.output, h.histogram])));
    });
    return () => {
      un.then((f) => f());
    };
  }, []);

  // Following: re-fetch the shared model every 2 s; saved edits replace the read-only text.
  useEffect(() => {
    if (!following) return;
    let live = true;
    const t = setInterval(async () => {
      try {
        const m = await api.shareFetch(following.url, following.code);
        if (!live) return;
        setFollowError(null);
        if (m.sha256 !== followedSha.current) {
          followedSha.current = m.sha256;
          setText(m.text);
          setSavedText(m.text);
        }
      } catch (e) {
        if (!live) return;
        const message = errorText(e);
        setFollowError(message);
        // Retrying a wrong code would count towards (or keep) the share's lockout.
        if (/pairing code|locked/i.test(message)) clearInterval(t);
      }
    }, 2000);
    return () => {
      live = false;
      clearInterval(t);
    };
  }, [following]);

  // Sharing: notice a lockout (too many wrong codes).
  useEffect(() => {
    if (!sharing || sharing.locked) return;
    const t = setInterval(() => api.shareStatus().then((s) => s && setSharing(s)), 3000);
    return () => clearInterval(t);
  }, [sharing]);

  const loadText = (t: string, p: string | null) => {
    setFollowing(null);
    setText(t);
    setSavedText(t);
    setPath(p);
    setResult(null);
    setHistograms({});
    setSelected(null);
    setError(null);
  };

  const run = useCallback(async () => {
    if (running) return;
    setRunning(true);
    setError(null);
    setResult(null);
    setHistograms({});
    setProgress(null);
    try {
      const r = await api.run(
        text,
        trials ? Number(trials) : undefined,
        seed ? Number(seed) : undefined,
        sampling || undefined,
        path,
      );
      if (path) setHistoryVersion((v) => v + 1);
      setResult(r.result);
      setHistograms(Object.fromEntries(r.histograms.map((h) => [h.output, h.histogram])));
    } catch (e) {
      setError(errorText(e));
    } finally {
      setRunning(false);
    }
  }, [running, text, trials, seed, sampling, path]);

  const stop = () => api.cancel();

  const openFile = async () => {
    if (!isTauri) return;
    const p = await open({ filters: [{ name: "8ball model", extensions: ["yaml", "yml", "json", "age"] }] });
    if (typeof p === "string") loadText(await withPassphrase(p, () => api.readText(p)), p);
  };

  const saveFile = async (as = false) => {
    if (isBridge && path && !as) {
      await withPassphrase(path, () => api.writeText(path, text));
      // Encrypted models keep no (plaintext) history.
      await api.historySnapshot(path, text, "save").catch(() => undefined);
      setSavedText(text);
      setHistoryVersion((v) => v + 1);
      return;
    }
    if (!isTauri) return;
    let p = path;
    if (!p || as) {
      const chosen = await save({ defaultPath: `${(model?.name ?? "model").replace(/[^\w-]+/g, "-").toLowerCase()}.8ball.yaml`, filters: [{ name: "8ball model", extensions: ["yaml"] }, { name: "Encrypted 8ball model", extensions: ["age"] }] });
      if (!chosen) return;
      p = chosen;
    }
    const target = p;
    await withPassphrase(target, () => api.writeText(target, text));
    await api.historySnapshot(p, text, "save").catch(() => undefined);
    setPath(p);
    setSavedText(text);
    setHistoryVersion((v) => v + 1);
  };

  /** Editing a followed model starts from an unsaved copy. */
  const makeCopy = () => {
    setFollowing(null);
    setSavedText("");
    if (isTauri) void saveFile(true);
  };
  const saveOrCopy = (as = false) => (following ? makeCopy() : saveFile(as));

  const shareLan = async () => {
    setError(null);
    if (!path) {
      setError("Save the model to a file first: sharing serves the saved file.");
      return;
    }
    try {
      setSharing(await api.shareStart(path));
    } catch (e) {
      setError(errorText(e));
    }
  };
  const stopSharing = () => api.shareStop().then(() => setSharing(null));

  const openShared = async (url: string, code: string) => {
    try {
      const m = await api.shareFetch(url, code);
      loadText(m.text, null);
      followedSha.current = m.sha256;
      setFollowError(null);
      setFollowing({ url, code, host: url.replace(/^https?:\/\//, "").replace(/\/.*$/, "") });
      setFollowAsk(null);
    } catch (e) {
      setFollowAsk({ error: errorText(e) });
    }
  };

  const exportReport = async () => {
    if (!isTauri) return;
    const base = (model?.name ?? "model").replace(/[^\w-]+/g, "-").toLowerCase();
    const p = await save({ defaultPath: `${base}-report.html`, filters: [{ name: "HTML report", extensions: ["html"] }] });
    if (!p) return;
    try {
      await api.exportReport(text, p, trials ? Number(trials) : undefined, seed ? Number(seed) : undefined, path);
    } catch (e) {
      setError(errorText(e));
    }
  };

  const editText = (t: string) => {
    if (!following) setText(t);
  };

  const editModel = async (m: Model) => {
    if (following) return;
    try {
      setText(await api.toYaml(m));
    } catch (e) {
      setError(errorText(e));
    }
  };

  const keyRef = useRef<(e: KeyboardEvent) => void>(() => {});
  keyRef.current = (e: KeyboardEvent) => {
    const mod = e.metaKey || e.ctrlKey;
    if (mod && e.key === "Enter") {
      e.preventDefault();
      run();
    } else if (mod && e.key.toLowerCase() === "s") {
      e.preventDefault();
      saveOrCopy(e.shiftKey);
    } else if (mod && e.key.toLowerCase() === "o") {
      e.preventDefault();
      openFile();
    } else if (mod && e.key.toLowerCase() === "k") {
      e.preventDefault();
      setPalette((v) => !v);
    } else if (e.key === "Escape" && running) {
      stop();
    }
  };
  useEffect(() => {
    const h = (e: KeyboardEvent) => keyRef.current(e);
    window.addEventListener("keydown", h);
    return () => window.removeEventListener("keydown", h);
  }, []);

  const means = useMemo(() => {
    const m: Record<string, number> = {};
    result?.outputs.forEach((o) => o.summary && (m[o.name] = o.summary.mean));
    return m;
  }, [result]);

  const problems = [
    ...(validation?.parse_error ? [{ severity: "error", code: "YAML", path: `line ${validation.parse_error.line ?? "?"}`, message: validation.parse_error.message.split("\n")[0] }] : []),
    ...(validation?.diagnostics ?? []),
  ];
  const errors = problems.filter((p) => p.severity === "error").length;

  const commands: Command[] = [
    { id: "run", label: "Run simulation", hint: "⌘↵", action: run },
    { id: "stop", label: "Stop simulation", hint: "Esc", action: stop },
    { id: "open", label: "Open model…", hint: "⌘O", action: openFile },
    { id: "save", label: "Save", hint: "⌘S", action: () => saveOrCopy() },
    { id: "saveas", label: "Save as…", hint: "⇧⌘S", action: () => saveOrCopy(true) },
    { id: "share", label: "Share on LAN", action: shareLan },
    { id: "follow", label: "Open shared model…", action: () => setFollowAsk({ error: null }) },
    { id: "new", label: "New model", action: () => loadText(BLANK, null) },
    { id: "report", label: "Export HTML report…", action: exportReport },
    { id: "v-forecast", label: "Show forecast", action: () => setRightView("forecast") },
    { id: "v-tornado", label: "Show tornado / spider", action: () => setRightView("tornado") },
    { id: "v-charts", label: "Show overlay & scatter", action: () => setRightView("charts") },
    { id: "v-timeseries", label: "Show time series (forecast data)", action: () => setRightView("timeseries") },
    { id: "v-panel", label: "Show panel forecasting (many series, backtests, reconciliation)", action: () => setRightView("panel") },
    { id: "v-classify", label: "Show ABC/XYZ classification", action: () => setRightView("classify") },
    { id: "v-optimize", label: "Show optimization (OptQuest)", action: () => setRightView("optimize") },
    { id: "v-whatif", label: "Show decision table and 2D simulation", action: () => setRightView("whatif") },
    { id: "v-history", label: "Show history", action: () => setRightView("history") },
    { id: "assistant", label: "Open assistant (build, explain, review with AI)", action: () => setAssistant(true) },
    { id: "sheet", label: "Show sheet", action: () => setView("sheet") },
    { id: "code", label: "Show YAML", action: () => setView("code") },
    ...templates.map((t) => ({ id: `tpl-${t.id}`, label: `Open template: ${t.name}`, action: () => loadText(t.text, null) })),
  ];

  const passphraseDialog = passphraseAsk && (
    <div className="overlay">
      <form
        className="palette passphrase"
        role="dialog"
        aria-modal="true"
        aria-labelledby="passphrase-title"
        onSubmit={(e) => {
          e.preventDefault();
          passphraseAsk.answer(String(new FormData(e.currentTarget).get("passphrase") ?? ""));
        }}
      >
        <h3 id="passphrase-title">Passphrase for {passphraseAsk.file.split(/[\\/]/).pop()}</h3>
        <p className="muted">{/wrong/i.test(passphraseAsk.message) ? "Wrong passphrase; try again." : "This file is encrypted."}</p>
        <input type="password" name="passphrase" aria-label="Passphrase" autoFocus required />
        <div className="actions">
          <button type="button" className="ghost" onClick={() => passphraseAsk.answer(null)}>Cancel</button>
          <button type="submit">Unlock</button>
        </div>
      </form>
    </div>
  );

  if (!hasEngine) {
    return <div className="empty full">The 8ball engine runs inside the desktop app. Start it with <code>npm run tauri dev</code>.</div>;
  }

  if (!ready || !validation) {
    return (
      <>
        <div className="empty full muted">Loading…</div>
        {passphraseDialog}
      </>
    );
  }

  return (
    <div className="shell">
      <header className="bar">
        <span className="brand" aria-label="8ball">8ball</span>
        <div className="title">
          <span className="model-name">{model?.name ?? "Untitled model"}</span>
          <span className="file muted">{path ? path.split("/").pop() : "unsaved"}{dirty ? " •" : ""}</span>
        </div>
        <select
          className="template-select"
          value=""
          onChange={(e) => {
            const t = templates.find((x) => x.id === e.target.value);
            if (t) loadText(t.text, null);
          }}
          aria-label="Open template"
        >
          <option value="">Templates…</option>
          {templates.map((t) => (
            <option key={t.id} value={t.id}>{t.name}</option>
          ))}
        </select>
        <button className="ghost" onClick={openFile} title="Open (⌘O)">Open</button>
        <button className="ghost" onClick={() => saveOrCopy()} title="Save (⌘S)">Save</button>
        <button className="ghost" onClick={shareLan} title="Share the saved model read-only on the local network">Share on LAN</button>
        <button className="ghost" onClick={() => setFollowAsk({ error: null })} title="Follow a model shared on the local network">Open shared model…</button>
        <button className="ghost" onClick={exportReport} title="Export an HTML report" disabled={!isTauri || errors > 0}>Report</button>
        <div className="spacer" />
        <label className="field inline compact">
          <span>Trials</span>
          <input value={trials} onChange={(e) => setTrials(e.target.value.replace(/[^\d]/g, ""))} placeholder={String(model?.settings?.trials ?? 1000)} inputMode="numeric" />
        </label>
        <label className="field inline compact">
          <span>Sampling</span>
          <select value={sampling} onChange={(e) => setSampling(e.target.value as Sampling | "")}>
            <option value="">{model?.settings?.sampling?.replace("_", " ") ?? "monte carlo"}</option>
            <option value="monte_carlo">Monte Carlo</option>
            <option value="latin_hypercube">Latin hypercube</option>
            <option value="sobol">Sobol</option>
          </select>
        </label>
        <label className="field inline compact">
          <span>Seed</span>
          <input value={seed} onChange={(e) => setSeed(e.target.value.replace(/[^\d]/g, ""))} placeholder={model?.settings?.seed?.toString() ?? "random"} inputMode="numeric" />
        </label>
        {running ? (
          <button className="danger" onClick={stop} title="Stop (Esc)">■ Stop</button>
        ) : (
          <button className="primary" onClick={run} disabled={errors > 0} title="Run (⌘↵)">▶ Run</button>
        )}
      </header>
      <div className="progress" aria-hidden={!running}>
        <div style={{ width: running && progress ? `${(100 * progress.done) / progress.total}%` : running ? "8%" : "0%" }} />
      </div>

      {sharing && (
        <div className={`banner share ${sharing.locked ? "bad" : ""}`} role="status">
          {sharing.locked ? (
            <span>Sharing locked after too many wrong pairing codes. Stop and share again for a new code.</span>
          ) : (
            <span>
              Sharing <b>{sharing.path.split(/[\\/]/).pop()}</b> on LAN at <code className="share-url">{sharing.url}</code>, code <b className="share-code">{sharing.code}</b>. Followers see each save, read-only; plain HTTP, the code is the only guard.
            </span>
          )}
          <button className="ghost small" onClick={stopSharing}>Stop sharing</button>
        </div>
      )}
      {following && (
        <div className="banner share warn" role="status">
          <span>
            Following {following.host} — read-only.{followError ? ` ${followError}` : ""}
          </span>
          <button className="ghost small" onClick={makeCopy}>Make a copy</button>
        </div>
      )}

      <main className="split">
        <section className="pane left">
          <nav className="tabs">
            <div className="tab-group" role="tablist">
              <button role="tab" aria-selected={view === "sheet"} className={view === "sheet" ? "active" : ""} onClick={() => setView("sheet")}>Sheet</button>
              <button role="tab" aria-selected={view === "code"} className={view === "code" ? "active" : ""} onClick={() => setView("code")}>YAML</button>
            </div>
            <div className="spacer" />
            <button className="ghost small" onClick={() => setAssistant(true)} title="Assistant: build, explain and review with AI">✦ Assistant</button>
            <button className="ghost small" onClick={() => setPalette(true)} title="Command palette (⌘K)">⌘K</button>
          </nav>
          <div className="pane-body">
            {view === "code" ? (
              <CodeEditor key={following ? "read-only" : "editable"} readOnly={!!following} value={text} onChange={editText} parseError={validation?.parse_error ?? null} diagnostics={validation?.diagnostics ?? []} />
            ) : model ? (
              <>
                {!validation?.model && <div className="banner warn">The YAML has a syntax error; showing the last valid model. Fix it in the YAML tab.</div>}
                <fieldset className="read-only-guard" disabled={!!following}>
                  <ModelSheet
                    model={model}
                    means={means}
                    onChange={editModel}
                    onEditAssumption={(a) => !following && setEditing(a)}
                    selectedOutput={selected}
                    onSelectOutput={setSelected}
                  />
                </fieldset>
              </>
            ) : (
              <div className="empty">Fix the YAML to use the sheet.</div>
            )}
          </div>
          <footer className={`problems ${errors ? "has-errors" : ""}`}>
            {problems.length === 0 ? (
              <span className="ok">✓ Model is valid</span>
            ) : (
              <ul>
                {problems.slice(0, 6).map((p, i) => (
                  <li key={i} className={p.severity}>
                    <b>{p.code}</b> <code>{p.path}</code> {p.message}
                  </li>
                ))}
                {problems.length > 6 && <li className="muted">… {problems.length - 6} more</li>}
              </ul>
            )}
          </footer>
        </section>

        <section className="pane right">
          <nav className="tabs view-tabs" role="tablist" aria-label="Analysis">
            {(["forecast", "charts", "tornado", "timeseries", "panel", "classify", "optimize", "whatif", "history"] as const).map((v) => (
              <button key={v} role="tab" aria-selected={rightView === v} className={rightView === v ? "active" : ""} onClick={() => setRightView(v)}>
                {{ forecast: "Forecast", charts: "Overlay & scatter", tornado: "Tornado", timeseries: "Time series", panel: "Panel", classify: "Classify", optimize: "Optimize", whatif: "Decision table · 2D", history: "History" }[v]}
              </button>
            ))}
          </nav>
          {error && <div className="banner bad" role="alert"><pre>{error}</pre></div>}
          {rightView === "forecast" && (
            <Results model={model} result={result} histograms={histograms} running={running} selected={selected} onSelect={setSelected} text={text} path={path} />
          )}
          {rightView === "charts" && <ChartsView model={model} result={result} />}
          {rightView === "tornado" && errors === 0 && <TornadoView text={text} path={path} model={model} selected={selected} onSelect={setSelected} />}
          {rightView === "tornado" && errors > 0 && <div className="empty muted">Fix the model's errors to compute the tornado.</div>}
          {rightView === "timeseries" && <TimeSeriesView model={model} path={path} onChange={editModel} />}
          {rightView === "panel" && <PanelView />}
          {rightView === "classify" && <ClassifyView />}
          {rightView === "optimize" && <OptimizeView text={text} path={path} model={model} errors={errors} onApply={editText} onChange={editModel} />}
          {rightView === "whatif" && <WhatIfView text={text} path={path} model={model} errors={errors} />}
          {rightView === "history" && (
            <HistoryPanel path={path} text={text} model={model} selected={selected} version={historyVersion} onLoadText={editText} />
          )}
        </section>
      </main>

      {editing && model?.assumptions?.[editing] && (
        <DistEditor
          name={editing}
          assumption={model.assumptions[editing]}
          onClose={() => setEditing(null)}
          onApply={(a) => {
            const m: Model = JSON.parse(JSON.stringify(model));
            m.assumptions![editing] = a;
            editModel(m);
            setEditing(null);
          }}
        />
      )}
      {palette && <CommandPalette commands={commands} onClose={() => setPalette(false)} />}
      {passphraseDialog}
      {followAsk && (
        <div className="overlay">
          <form
            className="palette passphrase"
            role="dialog"
            aria-modal="true"
            aria-labelledby="follow-title"
            onSubmit={(e) => {
              e.preventDefault();
              const f = new FormData(e.currentTarget);
              openShared(String(f.get("url") ?? "").trim(), String(f.get("code") ?? "").trim());
            }}
          >
            <h3 id="follow-title">Open shared model</h3>
            <p className="muted">Opens read-only and follows the sharer's saves. To edit, make a copy; to hand over, share your copy.</p>
            <input name="url" aria-label="Share URL" placeholder="http://192.168.1.20:4889" autoFocus required />
            <input name="code" aria-label="Pairing code" placeholder="6-digit code" inputMode="numeric" required />
            {followAsk.error && <p className="banner bad" role="alert">{followAsk.error}</p>}
            <div className="actions">
              <button type="button" className="ghost" onClick={() => setFollowAsk(null)}>Cancel</button>
              <button type="submit">Open</button>
            </div>
          </form>
        </div>
      )}
      {assistant && <AssistantPanel text={text} path={path} onUse={editText} onClose={() => setAssistant(false)} />}
    </div>
  );
}
