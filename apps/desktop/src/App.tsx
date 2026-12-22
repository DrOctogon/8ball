import { relocateSources } from "./modelUse";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { open, save } from "@tauri-apps/plugin-dialog";
import { getCurrentWindow } from "@tauri-apps/api/window";
import {
  api,
  errorText,
  hasEngine,
  isBridge,
  isTauri,
  type Histogram,
  type Model,
  type ReportKind,
  type Sampling,
  type ShareInfo,
  type SimResult,
  type Template,
  type Validation,
} from "./api";
import { CodeEditor, lineForPath } from "./components/CodeEditor";
import { DistEditor } from "./components/DistEditor";
import { SourcePanel } from "./components/SourcePanel";
import { ModelSheet } from "./components/ModelSheet";
import { Results } from "./components/Results";
import { CommandPalette, type Command } from "./components/CommandPalette";
import { ChartsView } from "./components/ChartsView";
import { HistoryPanel } from "./components/HistoryPanel";
import { TornadoView } from "./components/TornadoView";
import { DataSourcesPanel, TimeSeriesView } from "./components/TimeSeriesView";
import { OptimizeView } from "./components/OptimizeView";
import { PanelView } from "./components/PanelView";
import { ClassifyView } from "./components/ClassifyView";
import { PrepareView } from "./components/PrepareView";
import { RegressionView } from "./components/RegressionView";
import { EstimateView } from "./components/EstimateView";
import { WhatIfView } from "./components/WhatIfView";
import { TreeView } from "./components/TreeView";
import { ScenariosView } from "./components/ScenariosView";
import { FitView } from "./components/FitView";
import { ResampleView } from "./components/ResampleView";
import { VoiView } from "./components/VoiView";
import { DiscoverView } from "./components/DiscoverView";
import { BootstrapView } from "./components/BootstrapView";
import { AssistantPanel } from "./components/AssistantPanel";
import { Tabs } from "./components/Tabs";
import { MenuButton } from "./components/MenuButton";
import { RunSettings } from "./components/RunSettings";
import { TemplateGallery, type Category } from "./components/TemplateGallery";
import { WELCOME_KEY, Welcome } from "./components/Welcome";
import { ImportExcel } from "./components/ImportExcel";
import { Modal } from "./components/Modal";
import { UnsavedPrompt } from "./components/UnsavedPrompt";
import { ErrorBanner } from "./components/ErrorBanner";
import { describeLocation, explainError, explainFileError, looksLikeModel, notAModel, PassphraseCancelled, type Explained } from "./errors";
import { rescue } from "./rescue";
import { pushSnapshot } from "./history";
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

type View = "distribution" | "tornado" | "charts" | "fit" | "timeseries" | "panel" | "optimize" | "whatif" | "tree" | "scenarios" | "classify" | "regression" | "estimate" | "sources" | "prepare" | "bootstrap" | "discover" | "voi" | "resample" | "history";
type Group = "results" | "forecasting" | "decisions" | "data" | "history";

/** The analysis pane: task groups, each with its views (first = default). */
const GROUPS: { id: Group; label: string; views: { id: View; label: string }[] }[] = [
  { id: "results", label: "Results", views: [{ id: "distribution", label: "Distribution" }, { id: "tornado", label: "Tornado" }, { id: "charts", label: "Overlay & scatter" }, { id: "fit", label: "Fit to data" }, { id: "bootstrap", label: "Precision (bootstrap)" }] },
  { id: "forecasting", label: "Forecasting", views: [{ id: "timeseries", label: "Time series" }, { id: "panel", label: "Many series (panel)" }] },
  { id: "decisions", label: "Decisions", views: [{ id: "optimize", label: "Optimize" }, { id: "whatif", label: "Decision table · 2D" }, { id: "tree", label: "Tree" }, { id: "scenarios", label: "Scenarios" }, { id: "discover", label: "Scenario discovery" }, { id: "voi", label: "Value of information" }] },
  { id: "data", label: "Data", views: [{ id: "classify", label: "Classify (ABC/XYZ)" }, { id: "sources", label: "Data sources" }, { id: "prepare", label: "Prepare" }, { id: "resample", label: "Resample" }, { id: "regression", label: "Regression" }, { id: "estimate", label: "Estimate" }] },
  { id: "history", label: "History", views: [{ id: "history", label: "History" }] },
];
const groupOf = (v: View) => GROUPS.find((g) => g.views.some((x) => x.id === v))!;

/** Where ⌘Z means "undo my typing": the YAML editor, text areas, text inputs (a Sheet cell only while it holds an unsaved entry). */
function ownsUndo(target: EventTarget | null): boolean {
  const el = target as HTMLElement | null;
  if (!el?.closest) return false;
  if (el.closest(".cm-editor") || el instanceof HTMLTextAreaElement) return true;
  if (el instanceof HTMLInputElement && !["checkbox", "radio", "button"].includes(el.type)) return !el.classList.contains("cell") || el.value !== el.defaultValue;
  return false;
}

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
  // A forecast- or estimate-backed assumption opens its source; this switches to defining a distribution instead.
  const [replacingSource, setReplacingSource] = useState(false);
  // A new assumption's name, until its editor is applied (nothing is added to the model before that).
  const [creating, setCreating] = useState<string | null>(null);
  const [selected, setSelected] = useState<string | null>(null);

  const [trials, setTrials] = useState("");
  const [sampling, setSampling] = useState<Sampling | "">("");
  const [seed, setSeed] = useState("");
  const [running, setRunning] = useState(false);
  const [progress, setProgress] = useState<{ done: number; total: number } | null>(null);
  const [result, setResult] = useState<SimResult | null>(null);
  // The model text the shown result was run on, to flag results that no longer match the model.
  const [resultText, setResultText] = useState("");
  const [histograms, setHistograms] = useState<Record<string, Histogram>>({});
  const [error, setError] = useState<string | null>(null);
  // A failed open, save or export: shown under the header until dismissed.
  const [notice, setNotice] = useState<(Explained & { action?: { label: string; run: () => void } }) | null>(null);
  const [palette, setPalette] = useState(false);
  const [assistant, setAssistant] = useState(false);
  const [ready, setReady] = useState(false);
  const [rightView, setRightView] = useState<View>("distribution");
  // The view last shown in each group, so switching groups returns to it.
  const [lastViews, setLastViews] = useState<Partial<Record<Group, View>>>({});
  const [gallery, setGallery] = useState<{ category?: Category } | null>(null);
  const [importing, setImporting] = useState<{ path: string | null } | null>(null);
  const [welcome, setWelcome] = useState(() => !localStorage.getItem(WELCOME_KEY));
  const [jump, setJump] = useState<{ line: number } | null>(null);
  const [flash, setFlash] = useState<{ node: string; path: string } | null>(null);
  const [historyVersion, setHistoryVersion] = useState(0);
  const passphraseAnswer = useRef<Promise<string | null> | null>(null);
  const passphraseVersion = useRef(0);
  const [sharing, setSharing] = useState<ShareInfo | null>(null);
  const [following, setFollowing] = useState<{ url: string; code: string; host: string } | null>(null);
  const [followError, setFollowError] = useState<string | null>(null);
  const followedSha = useRef("");
  const [followAsk, setFollowAsk] = useState<{ error: string | null } | null>(null);
  // Set while a prompt asks what to do with unsaved changes before `proceed` replaces the model or closes the window.
  const [replaceAsk, setReplaceAsk] = useState<{ proceed: () => void } | null>(null);
  const [passphraseAsk, setPassphraseAsk] = useState<{ file: string; message: string; answer: (p: string | null) => void } | null>(null);

  const debounced = useDebounced(text, 150);
  // An edit made through the model (sheet, tree, …) is shown at once: converting it to YAML and
  // validating it are asynchronous, and a second quick edit must build on the first, not on the
  // model from before it. Cleared when the validation of that YAML arrives or the text changes otherwise.
  const [optimistic, setOptimistic] = useState<{ model: Model; text: string | null } | null>(null);
  const textRef = useRef(text);
  textRef.current = text;
  if (text !== "") Object.assign(rescue, { text, savedText, path });
  const model = optimistic?.model ?? validation?.model ?? lastGoodModel;
  const dirty = text !== savedText;
  // Model-level undo: snapshots of the text before each app edit (Sheet, editors, Add to model).
  // YAML typing is not recorded here: the YAML editor keeps its own history.
  const history = useRef<{ past: string[]; future: string[] }>({ past: [], future: [] });
  const [toast, setToast] = useState<{ message: string; text: string } | null>(null);
  // True from the first YAML keystroke after an app edit, undo or load: that burst is already one undo step.
  const typing = useRef(false);
  const savedRef = useRef(savedText);
  savedRef.current = savedText;
  // Model edits still converting to YAML: undo and the unsaved-changes check wait for them.
  const settled = useRef<Promise<unknown>>(Promise.resolve());
  const hasUnsaved = async () => {
    await settled.current;
    return textRef.current !== savedRef.current;
  };
  /** Run `proceed` now, or after the user decides what to do with unsaved changes. */
  const guard = async (proceed: () => void) => ((await hasUnsaved()) ? setReplaceAsk({ proceed }) : proceed());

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
        if ((await passphraseAnswer.current) === null) throw new PassphraseCancelled();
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
          setWelcome(false);
        }
        // After the error screen's "Try again": the model that was open.
        if (rescue.text) {
          start = rescue.text;
          setSavedText(rescue.savedText);
          setPath(rescue.path);
        } else setSavedText(start);
        setText(start);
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
      if (debounced !== textRef.current) return; // a newer text is being validated
      setValidation(v);
      if (v.model) setLastGoodModel(v.model);
      setOptimistic((o) => (o && o.text === debounced ? null : o));
    });
  }, [debounced]);

  // Text changed by anything other than the pending model edit (YAML editing, open, follow).
  useEffect(() => {
    setOptimistic((o) => (o && o.text !== null && o.text !== text ? null : o));
  }, [text]);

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

  // Closing the window with unsaved changes asks first (the Tauri window's close request).
  useEffect(() => {
    if (!isTauri) return;
    const un = getCurrentWindow().onCloseRequested(async (e) => {
      // Tauri waits for this handler before it decides whether the window closes.
      if (!(await hasUnsaved())) return;
      e.preventDefault();
      setReplaceAsk({ proceed: () => void getCurrentWindow().destroy() });
    });
    return () => {
      un.then((f) => f());
    };
  }, []);

  const loadText = (t: string, p: string | null) => {
    history.current = { past: [], future: [] };
    typing.current = false;
    setToast(null);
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
      setResultText(text);
      setHistograms(Object.fromEntries(r.histograms.map((h) => [h.output, h.histogram])));
    } catch (e) {
      setError(errorText(e));
    } finally {
      setRunning(false);
    }
  }, [running, text, trials, seed, sampling, path]);

  const stop = () => api.cancel();

  /** Run a file operation that may fail: the failure shows under the header with what to do next. */
  const attempt = async <T,>(op: "open" | "save" | "export", file: string | null, f: () => Promise<T>): Promise<T | undefined> => {
    try {
      return await f();
    } catch (e) {
      if (!(e instanceof PassphraseCancelled)) setNotice(explainFileError(op, file ?? "the file", errorText(e)));
    }
  };

  /** Read a model file and replace the open model with it (asking first when `ask` and there are unsaved changes). */
  const readModel = async (file: string, ask: boolean) => {
    const opened = await attempt("open", file, () => withPassphrase(file, () => api.readText(file)));
    if (opened == null) return;
    const load = () => (ask ? guard(() => loadText(opened, file)) : loadText(opened, file));
    if (!looksLikeModel(opened)) {
      // Valid text without a schema line: say so, but let the user open it and fix it in the YAML tab.
      return setNotice({ ...notAModel(file, `The file has no "schema: 8ball/…" line. It starts:\n${opened.slice(0, 200)}`), action: { label: "Open anyway", run: () => { setNotice(null); load(); } } });
    }
    setNotice(null);
    load();
  };

  const openFile = async () => {
    if (!isTauri) return;
    const p = await attempt("open", null, () => open({ filters: [{ name: "8ball model", extensions: ["yaml", "yml", "json", "age"] }] }));
    if (typeof p !== "string") return;
    // An encrypted file asks for its passphrase, which then also seals the open model when it is saved:
    // decide about unsaved changes (Save uses the open model's passphrase) before reading it.
    if (/\.age$/i.test(p) && (await hasUnsaved())) return guard(() => void readModel(p, false));
    await readModel(p, true);
  };

  /** File → Import Excel…: the native dialog picks the workbook; the dev bridge types its path. */
  const importExcel = async () => {
    if (!isTauri) return setImporting({ path: null });
    const p = await open({ filters: [{ name: "Spreadsheet", extensions: ["xlsx", "xlsm", "xls", "ods"] }] });
    if (typeof p === "string") setImporting({ path: p });
  };

  /** Save the model; true when it is on disk (false: cancelled, failed with a notice, or not possible here). */
  const saveFile = async (as = false): Promise<boolean> => (await attempt("save", path, () => writeModel(as))) ?? false;
  const writeModel = async (as: boolean): Promise<boolean> => {
    if (isBridge && path && !as) {
      await withPassphrase(path, () => api.writeText(path, text));
      // Encrypted models keep no (plaintext) history.
      await api.historySnapshot(path, text, "save").catch(() => undefined);
      setSavedText(text);
      setNotice(null);
      setHistoryVersion((v) => v + 1);
      return true;
    }
    if (!isTauri) return false;
    let p = path;
    if (!p || as) {
      const chosen = await save({ defaultPath: `${(model?.name ?? "model").replace(/[^\w-]+/g, "-").toLowerCase()}.8ball.yaml`, filters: [{ name: "8ball model", extensions: ["yaml"] }, { name: "Encrypted 8ball model", extensions: ["age"] }] });
      if (!chosen) return false;
      p = chosen;
    }
    const target = p;
    // First Save / Save As: data files the model names are rewritten relative to where it now lives.
    let out = text;
    const moved = model && target !== path ? relocateSources(model, path, target) : null;
    if (moved) {
      out = await api.toYaml(moved);
      commit(out, "Make data paths relative to the saved model");
    }
    await withPassphrase(target, () => api.writeText(target, out));
    await api.historySnapshot(p, out, "save").catch(() => undefined);
    setPath(p);
    setSavedText(out);
    setNotice(null);
    setHistoryVersion((v) => v + 1);
    return true;
  };

  /** Editing a followed model starts from an unsaved copy. */
  const makeCopy = () => {
    setFollowing(null);
    setSavedText("");
    if (isTauri) void saveFile(true);
  };
  const saveOrCopy = async (as = false) => (following ? (makeCopy(), false) : saveFile(as));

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
      guard(() => {
        loadText(m.text, null);
        followedSha.current = m.sha256;
        setFollowError(null);
        setFollowing({ url, code, host: url.replace(/^https?:\/\//, "").replace(/\/.*$/, "") });
        setFollowAsk(null);
      });
    } catch (e) {
      setFollowAsk({ error: errorText(e) });
    }
  };

  const exportReport = async (kind: ReportKind = "html") => {
    if (!isTauri) return;
    const base = (model?.name ?? "model").replace(/[^\w-]+/g, "-").toLowerCase();
    const ext = kind.endsWith("xlsx") ? "xlsx" : kind.endsWith("pdf") ? "pdf" : "html";
    const filter = { html: "HTML report", pdf: "PDF report", xlsx: "Excel workbook" }[ext];
    const stem = kind.startsWith("scenarios") ? "scenarios" : ext === "xlsx" ? "results" : "report";
    const p = await save({ defaultPath: `${base}-${stem}.${ext}`, filters: [{ name: filter, extensions: [ext] }] });
    if (!p) return;
    await attempt("export", p, () => api.exportReport(text, p, trials ? Number(trials) : undefined, seed ? Number(seed) : undefined, path, kind));
  };

  /** Typing in the YAML editor: the editor keeps its own history, and a burst of typing is one app-undo step. */
  const editYaml = (t: string) => {
    if (following || t === textRef.current) return;
    if (!typing.current) {
      typing.current = true;
      pushSnapshot(history.current.past, textRef.current);
      history.current.future = [];
    }
    setText(t);
  };

  /** An edit made by the app: becomes the text and can be undone. `note` also offers Undo in a toast. */
  const commit = (t: string, note?: string) => {
    if (t === textRef.current) return;
    pushSnapshot(history.current.past, textRef.current);
    history.current.future = [];
    typing.current = false;
    textRef.current = t;
    setText(t);
    setToast(note ? { message: note, text: t } : null);
  };
  const editText = (t: string) => {
    if (!following) commit(t);
  };

  const stepHistory = async (from: "past" | "future") => {
    await settled.current;
    if (following) return;
    const h = history.current;
    // Snapshots equal to the text on screen (the YAML editor's own undo got there first) are no step.
    let t: string | undefined;
    do t = h[from].pop();
    while (t !== undefined && t === textRef.current);
    if (t === undefined) return;
    pushSnapshot(h[from === "past" ? "future" : "past"], textRef.current);
    typing.current = false;
    textRef.current = t;
    setOptimistic(null);
    setText(t);
    setToast(null);
  };

  // A toast offers Undo for a few seconds, and goes when the text changes by other means.
  useEffect(() => {
    if (!toast) return;
    if (toast.text !== text) return setToast(null);
    const t = setTimeout(() => setToast(null), 10_000);
    return () => clearTimeout(t);
  }, [toast, text]);

  const editModel = (m: Model, note?: string) => {
    const done = applyModel(m, note);
    settled.current = Promise.all([settled.current, done]);
    return done;
  };
  const applyModel = async (m: Model, note?: string) => {
    if (following) return;
    setOptimistic({ model: m, text: null });
    try {
      const y = await api.toYaml(m);
      setOptimistic((o) => (o && o.model === m ? { model: m, text: y } : o));
      commit(y, note);
    } catch (e) {
      setOptimistic((o) => (o && o.model === m ? null : o));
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
    } else if ((mod && e.key.toLowerCase() === "z" && !e.altKey) || (e.ctrlKey && e.key.toLowerCase() === "y")) {
      // Text fields, the YAML editor and open dialogs keep their own undo.
      if (ownsUndo(e.target) || document.querySelector('[aria-modal="true"]')) return;
      e.preventDefault();
      stepHistory(e.key.toLowerCase() === "z" && !e.shiftKey ? "past" : "future");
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
  const runBlocked = errors > 0 ? `Fix the ${errors === 1 ? "error" : `${errors} errors`} listed under the sheet to run the model.` : null;

  const showView = (v: View) => {
    setRightView(v);
    setLastViews((l) => ({ ...l, [groupOf(v).id]: v }));
  };
  const showGroup = (g: Group) => showView(lastViews[g] ?? GROUPS.find((x) => x.id === g)!.views[0].id);
  const group = groupOf(rightView);

  /** Show a problem where it can be fixed: its row in the sheet, else its line in the YAML. */
  const jumpToProblem = (p: { code: string; path: string }) => {
    const [section, name] = p.path.split(".");
    // An output is shown on its formula (or assumption) row.
    const rowSection = section === "outputs" ? (name in (model?.formulas ?? {}) ? "formulas" : "assumptions") : section;
    const row = p.code !== "YAML" && validation?.model && name && ["inputs", "assumptions", "formulas", "decisions"].includes(rowSection) ? `${rowSection}.${name}` : null;
    if (row) {
      setView("sheet");
      setFlash({ node: row, path: p.path });
      return;
    }
    setView("code");
    setJump({ line: p.code === "YAML" ? validation?.parse_error?.line ?? 1 : (lineForPath(text, p.path) ?? 0) + 1 });
  };

  useEffect(() => {
    if (!flash || view !== "sheet") return;
    setFlash(null);
    const row = document.querySelector<HTMLElement>(`.sheet [data-node="${CSS.escape(flash.node)}"]`);
    if (!row) {
      // Not a row in the sheet after all: show it in the YAML.
      setView("code");
      setJump({ line: (lineForPath(text, flash.path) ?? 0) + 1 });
      return;
    }
    row.scrollIntoView({ block: "center" });
    (row.querySelector<HTMLElement>("input.cell, button.dist-edit") ?? row).focus();
    row.classList.add("flash");
    setTimeout(() => row.classList.remove("flash"), 1600);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [flash, view]);

  const dismissWelcome = () => {
    localStorage.setItem(WELCOME_KEY, "1");
    setWelcome(false);
  };

  const commands: Command[] = [
    { id: "run", label: "Run simulation", hint: "⌘↵", action: run },
    { id: "stop", label: "Stop simulation", hint: "Esc", action: stop },
    { id: "undo", label: "Undo last model edit", hint: "⌘Z", action: () => stepHistory("past") },
    { id: "redo", label: "Redo model edit", hint: "⇧⌘Z", action: () => stepHistory("future") },
    { id: "open", label: "Open model…", hint: "⌘O", action: openFile },
    { id: "import-excel", label: "Import Excel…", action: importExcel },
    { id: "save", label: "Save", hint: "⌘S", action: () => saveOrCopy() },
    { id: "saveas", label: "Save as…", hint: "⇧⌘S", action: () => saveOrCopy(true) },
    { id: "share", label: "Share on LAN", action: shareLan },
    { id: "follow", label: "Open shared model…", action: () => setFollowAsk({ error: null }) },
    { id: "new", label: "New model", action: () => guard(() => loadText(BLANK, null)) },
    { id: "report", label: "Export HTML report…", action: () => exportReport("html") },
    { id: "report-pdf", label: "Export PDF…", action: () => exportReport("pdf") },
    { id: "report-xlsx", label: "Export workbook…", action: () => exportReport("xlsx") },
    { id: "templates", label: "Browse templates…", action: () => setGallery({}) },
    { id: "welcome", label: "Show welcome screen (how 8ball works)", action: () => setWelcome(true) },
    { id: "v-distribution", label: "Results: distribution and certainty", action: () => showView("distribution") },
    { id: "v-tornado", label: "Results: tornado / spider", action: () => showView("tornado") },
    { id: "v-charts", label: "Results: overlay & scatter", action: () => showView("charts") },
    { id: "v-fit", label: "Results: fit distributions to data", action: () => showView("fit") },
    { id: "v-bootstrap", label: "Results: precision of statistics (bootstrap)", action: () => showView("bootstrap") },
    { id: "v-timeseries", label: "Forecasting: time series", action: () => showView("timeseries") },
    { id: "v-panel", label: "Forecasting: many series (panel, backtests, reconciliation)", action: () => showView("panel") },
    { id: "v-optimize", label: "Decisions: optimize (OptQuest)", action: () => showView("optimize") },
    { id: "v-whatif", label: "Decisions: decision table and 2D simulation", action: () => showView("whatif") },
    { id: "v-tree", label: "Decisions: decision tree (policy, break-even probabilities, EVPI)", action: () => showView("tree") },
    { id: "v-scenarios", label: "Decisions: scenarios (edit and compare named variants)", action: () => showView("scenarios") },
    { id: "v-discover", label: "Decisions: scenario discovery (when does an outcome happen?)", action: () => showView("discover") },
    { id: "v-voi", label: "Decisions: value of information (EVPI, EVPPI)", action: () => showView("voi") },
    { id: "v-classify", label: "Data: ABC/XYZ classification", action: () => showView("classify") },
    { id: "v-regression", label: "Data: Regression", action: () => showView("regression") },
    { id: "v-estimate", label: "Data: Estimate (elasticity, lift)", action: () => showView("estimate") },
    { id: "v-sources", label: "Data: data sources", action: () => showView("sources") },
    { id: "v-prepare", label: "Data: prepare (clean and reshape data)", action: () => showView("prepare") },
    { id: "v-resample", label: "Data: resample a dated series to weeks, months, quarters or years", action: () => showView("resample") },
    { id: "v-history", label: "History", action: () => showView("history") },
    { id: "assistant", label: "Open assistant (build, explain, review with AI)", action: () => setAssistant(true) },
    { id: "sheet", label: "Show sheet", action: () => setView("sheet") },
    { id: "code", label: "Show YAML", action: () => setView("code") },
    ...templates.map((t) => ({ id: `tpl-${t.id}`, label: `Open template: ${t.name}`, action: () => guard(() => loadText(t.text, null)) })),
  ];

  const passphraseDialog = passphraseAsk && (
    <Modal onClose={() => passphraseAsk.answer(null)}>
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
    </Modal>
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
          <span className="file muted">{path ? path.split(/[\\/]/).pop() : "unsaved"}{dirty ? " •" : ""}</span>
        </div>
        <button className="ghost wide-only" onClick={() => setGallery({})} title="Start from a worked example">Templates</button>
        <button className="ghost wide-only" onClick={openFile} title="Open (⌘O)">Open</button>
        <button className="ghost wide-only" onClick={() => saveOrCopy()} title="Save (⌘S)">Save</button>
        <MenuButton
          label="File"
          items={[
            { label: "New blank model", action: () => guard(() => loadText(BLANK, null)) },
            { label: "Templates…", action: () => setGallery({}) },
            { label: "Open…", hint: "⌘O", action: openFile },
            { label: "Import Excel…", action: importExcel },
            { label: "Save", hint: "⌘S", action: () => saveOrCopy() },
            { label: "Save as…", hint: "⇧⌘S", action: () => saveOrCopy(true) },
            "separator",
            { label: "Share on LAN", action: shareLan },
            { label: "Open shared model…", action: () => setFollowAsk({ error: null }) },
            "separator",
            { label: "Export HTML report…", action: () => exportReport("html"), disabled: !isTauri || errors > 0 },
            { label: "Export PDF…", action: () => exportReport("pdf"), disabled: !isTauri || errors > 0 },
            { label: "Export workbook…", action: () => exportReport("xlsx"), disabled: !isTauri || errors > 0 },
            "separator",
            { label: "Welcome & how it works", action: () => setWelcome(true) },
          ]}
        />
        <div className="spacer" />
        <label className="field inline compact">
          <span>Trials</span>
          <input value={trials} onChange={(e) => setTrials(e.target.value.replace(/[^\d]/g, ""))} placeholder={String(model?.settings?.trials ?? 1000)} inputMode="numeric" />
        </label>
        <RunSettings sampling={sampling} setSampling={setSampling} seed={seed} setSeed={setSeed} modelSampling={model?.settings?.sampling} modelSeed={model?.settings?.seed} />
        {running ? (
          <button className="danger" onClick={stop} title="Stop (Esc)">■ Stop</button>
        ) : (
          <button className="primary" onClick={run} disabled={errors > 0} title={runBlocked ?? "Run (⌘↵)"}>▶ Run</button>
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
            Following {following.host} — read-only.{followError ? ` ${explainError(followError).message}` : ""}
          </span>
          <button className="ghost small" onClick={makeCopy}>Make a copy</button>
        </div>
      )}

      {notice && <ErrorBanner explained={notice} action={notice.action} onDismiss={() => setNotice(null)} />}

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
              <CodeEditor key={following ? "read-only" : "editable"} readOnly={!!following} value={text} onChange={editYaml} parseError={validation?.parse_error ?? null} diagnostics={validation?.diagnostics ?? []} jump={jump} />
            ) : model ? (
              <>
                {!validation?.model && <div className="banner warn">The YAML has a syntax error; showing the last valid model. Fix it in the YAML tab.</div>}
                <fieldset className="read-only-guard" disabled={!!following}>
                  <ModelSheet
                    model={model}
                    means={means}
                    onChange={editModel}
                    onEditAssumption={(a) => !following && setEditing(a)}
                    onAddAssumption={(a) => !following && setCreating(a)}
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
              <>
                <p className="problems-title">
                  {errors > 0 && `${errors} ${errors === 1 ? "error blocks" : "errors block"} running`}
                  {errors > 0 && problems.length > errors && " · "}
                  {problems.length > errors && `${problems.length - errors} ${problems.length - errors === 1 ? "warning" : "warnings"}`}
                  <span className="muted"> · select one to go to it</span>
                </p>
                <ul>
                  {problems.slice(0, 6).map((p, i) => (
                    <li key={i} className={p.severity}>
                      <button className="problem" onClick={() => jumpToProblem(p)}>
                        <span className="sev">{p.severity === "error" ? "Error" : p.severity === "info" ? "Note" : "Warning"}:</span> {p.message.charAt(0).toUpperCase() + p.message.slice(1)}
                        <span className="where"> — {p.code === "YAML" ? `YAML ${p.path}` : describeLocation(p.path)} <code>{p.code}</code></span>
                      </button>
                    </li>
                  ))}
                  {problems.length > 6 && <li className="muted">… {problems.length - 6} more (all are marked in the YAML tab)</li>}
                </ul>
              </>
            )}
          </footer>
        </section>

        <section className="pane right">
          <nav className="tabs view-tabs">
            <Tabs label="Analysis" idPrefix="group" tabs={GROUPS} selected={group.id} onSelect={showGroup} />
          </nav>
          <div role="tabpanel" id="group-panel" aria-labelledby={`group-${group.id}`} className="group-panel">
            {group.views.length > 1 && (
              <nav className="tabs sub-tabs">
                <Tabs label={`${group.label} views`} idPrefix="view" tabs={group.views} selected={rightView} onSelect={showView} />
              </nav>
            )}
            <div {...(group.views.length > 1 ? { role: "tabpanel", id: "view-panel", "aria-labelledby": `view-${rightView}` } : {})}>
              {error && <ErrorBanner error={error} />}
              {result && !running && resultText !== text && ["distribution", "charts"].includes(rightView) && (
                <div className="banner warn stale" role="status">
                  <span>The model has changed since this run, so these results may not match it.</span>
                  {runBlocked ? <span className="warn">{runBlocked}</span> : <button className="small" onClick={run}>Run again</button>}
                </div>
              )}
              <div className="live-region" role="status">
                {result && !running && result.receipt.stop_reason === "cancelled" && ["distribution", "charts"].includes(rightView) && (
                  <div className="banner warn partial stale">
                    <span>
                      <b>Partial results.</b> The run was stopped after {result.receipt.trials_run.toLocaleString()} of {result.receipt.trials_requested.toLocaleString()} trials, so these numbers are less precise than a full run.
                    </span>
                    {runBlocked ? <span className="warn">{runBlocked}</span> : <button className="small" onClick={run}>Run again</button>}
                  </div>
                )}
              </div>
              {rightView === "distribution" && (
                <Results model={model} result={result} histograms={histograms} running={running} selected={selected} onSelect={setSelected} text={text} path={path} onRun={run} runBlocked={runBlocked} />
              )}
              {rightView === "charts" && (result ? <ChartsView model={model} result={result} /> : (
                <div className="empty">
                  <p>Run the model to compare forecasts side by side and see how each assumption relates to them.</p>
                  {runBlocked ? <p className="warn">{runBlocked}</p> : <button className="primary" onClick={run} disabled={running}>Run simulation</button>}
                </div>
              ))}
              {rightView === "tornado" && (runBlocked ? <div className="empty warn">{runBlocked}</div> : <TornadoView text={text} path={path} model={model} selected={selected} onSelect={setSelected} />)}
              {rightView === "fit" && <FitView model={model} onChange={editModel} />}
              {rightView === "bootstrap" && <BootstrapView text={text} path={path} model={model} errors={errors} trials={trials ? Number(trials) : undefined} seed={seed ? Number(seed) : undefined} />}
              {rightView === "timeseries" && (
                <TimeSeriesView model={model} path={path} onChange={editModel} onShowDataSources={() => showView("sources")} onBrowseTemplates={() => setGallery({ category: "Forecasting & data" })} />
              )}
              {rightView === "panel" && <PanelView />}
              {rightView === "classify" && <ClassifyView />}
              {rightView === "prepare" && <PrepareView model={model} text={text} path={path} onChange={editModel} />}
              {rightView === "resample" && <ResampleView />}
              {rightView === "regression" && <RegressionView model={model} onChange={editModel} />}
              {rightView === "estimate" && <EstimateView model={model} path={path} onChange={editModel} />}
              {rightView === "sources" && (model ? <DataSourcesPanel model={model} path={path} onChange={editModel} /> : <div className="empty">Fix the YAML to add data sources.</div>)}
              {rightView === "optimize" && <OptimizeView text={text} path={path} model={model} errors={errors} onApply={editText} onChange={editModel} />}
              {rightView === "whatif" && <WhatIfView text={text} path={path} model={model} errors={errors} />}
              {rightView === "tree" && <TreeView text={text} path={path} model={model} errors={errors} onChange={editModel} />}
              {rightView === "scenarios" && (
                <ScenariosView
                  text={text}
                  path={path}
                  model={model}
                  errors={errors}
                  trials={trials ? Number(trials) : undefined}
                  seed={seed ? Number(seed) : undefined}
                  sampling={sampling || undefined}
                  onChange={editModel}
                  onExport={exportReport}
                />
              )}
              {rightView === "discover" && <DiscoverView text={text} path={path} model={model} errors={errors} seed={seed ? Number(seed) : undefined} />}
              {rightView === "voi" && <VoiView text={text} path={path} model={model} errors={errors} seed={seed ? Number(seed) : undefined} />}
              {rightView === "history" && (
                <HistoryPanel path={path} text={text} model={model} selected={selected} version={historyVersion} onLoadText={editText} />
              )}
            </div>
          </div>
        </section>
      </main>

      {editing && model?.assumptions?.[editing] && (() => {
        const current = model.assumptions[editing];
        const closeEditor = () => {
          setEditing(null);
          setReplacingSource(false);
        };
        if ((current.from_forecast || current.from_estimate) && !replacingSource) {
          return (
            <SourcePanel
              name={editing}
              assumption={current}
              model={model}
              onClose={closeEditor}
              onOpenView={() => showView(current.from_forecast ? "timeseries" : "estimate")}
              onReplace={() => setReplacingSource(true)}
            />
          );
        }
        // Replacing a source starts from a plain assumption: nothing of the source survives Apply.
        const { from_forecast: _f, from_estimate: _e, ...plain } = current;
        return (
          <DistEditor
            name={editing}
            assumption={replacingSource ? plain : current}
            onClose={closeEditor}
            onApply={(a) => {
              const m: Model = JSON.parse(JSON.stringify(model));
              m.assumptions![editing] = a;
              editModel(m);
              closeEditor();
            }}
          />
        );
      })()}
      {creating && (
        <DistEditor
          name={creating}
          assumption={{}}
          onClose={() => setCreating(null)}
          onApply={(a) => {
            const m: Model = JSON.parse(JSON.stringify(model));
            m.assumptions = { ...(m.assumptions ?? {}), [creating]: a };
            editModel(m);
            setCreating(null);
          }}
        />
      )}
      {palette && <CommandPalette commands={commands} onClose={() => setPalette(false)} />}
      {passphraseDialog}
      {followAsk && (
        <Modal onClose={() => setFollowAsk(null)}>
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
            {followAsk.error && <ErrorBanner error={followAsk.error} />}
            <div className="actions">
              <button type="button" className="ghost" onClick={() => setFollowAsk(null)}>Cancel</button>
              <button type="submit">Open</button>
            </div>
          </form>
        </Modal>
      )}
      {gallery && (
        <TemplateGallery
          templates={templates}
          initialCategory={gallery.category}
          onOpen={(t) =>
            guard(() => {
              loadText(t.text, null);
              setGallery(null);
            })
          }
          onBlank={() =>
            guard(() => {
              loadText(BLANK, null);
              setGallery(null);
            })
          }
          onClose={() => setGallery(null)}
        />
      )}
      {importing && (
        <ImportExcel
          initialPath={importing.path}
          onLoad={(yaml) =>
            guard(() => {
              loadText(yaml, null);
              setImporting(null);
            })
          }
          onClose={() => setImporting(null)}
        />
      )}
      {welcome && (
        <Welcome
          exampleName={model?.name ?? "the example"}
          canOpenFile={isTauri}
          onTemplates={() => {
            dismissWelcome();
            setGallery({});
          }}
          onOpenFile={() => {
            dismissWelcome();
            void openFile();
          }}
          onBlank={() =>
            guard(() => {
              dismissWelcome();
              loadText(BLANK, null);
            })
          }
          onClose={dismissWelcome}
        />
      )}
      {assistant && <AssistantPanel text={text} path={path} model={model} onUse={editText} onChange={editModel} onClose={() => setAssistant(false)} />}
      {/* Always mounted, so a screen reader announces the toast when its text arrives. */}
      <div className="live-region" role="status">
        {toast && (
          <div className="toast">
            <span>{toast.message}</span>
            <button className="small" onClick={() => stepHistory("past")}>Undo</button>
          </div>
        )}
      </div>
      {replaceAsk && (
        <UnsavedPrompt
          name={path ? path.split(/[\\/]/).pop()! : model?.name ?? "Untitled model"}
          onCancel={() => setReplaceAsk(null)}
          onDiscard={() => {
            setReplaceAsk(null);
            replaceAsk.proceed();
          }}
          onSave={async () => {
            const saved = await saveOrCopy();
            setReplaceAsk(null);
            if (saved) replaceAsk.proceed();
          }}
        />
      )}
    </div>
  );
}
