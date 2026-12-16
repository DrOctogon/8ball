// Plain-language errors: a cause and a next step on top, the raw text under "Details".

/** What an error banner shows: `message` (cause), `next` (what to do), `retry` (trying again can help), raw `details`. */
export type Explained = { message: string; next?: string; retry?: boolean; details?: string };

/** The user dismissed the passphrase dialog: not a failure to report. */
export class PassphraseCancelled extends Error {
  constructor() {
    super("passphrase dialog cancelled");
  }
}

const baseName = (file: string) => file.split(/[\\/]/).pop() || file;

/** Text of a model file: 8ball models always start from a `schema: 8ball/…` line (YAML or JSON). */
export const looksLikeModel = (text: string) => /(^|[{,\s])["']?schema["']?\s*:\s*["']?8ball\//.test(text);

export function notAModel(file: string, details?: string): Explained {
  return {
    message: `${baseName(file)} isn't an 8ball model.`,
    next: "8ball models are text files with a \"schema: 8ball/v0\" line (saved as .8ball.yaml). Choose another file; for an Excel workbook use File → Import Excel….",
    details,
  };
}

/** A failed open, save or export, from the engine's `cannot read|write <path>: <io error>`. */
export function explainFileError(op: "open" | "save" | "export", file: string, raw: string): Explained {
  const text = raw.replace(/^(Error:\s*)+/, "").trim();
  const named = /^cannot (?:read|write) (.+?): /.exec(text)?.[1] ?? file;
  const name = baseName(named);
  const elsewhere = op === "open" ? "Choose another file with Open…." : "Choose another location with Save as….";
  const make = (message: string, next: string): Explained => ({ message, next, details: text });
  if (/valid UTF-8|binary/i.test(text)) return notAModel(named, text);
  if (/no such file|not found|os error (2|3)\b|cannot find the (file|path)/i.test(text))
    return make(`${name} isn't there any more.`, op === "open" ? "It may have been moved, renamed or deleted. Choose it again with Open…." : `The folder may have been moved or deleted. ${elsewhere}`);
  if (/permission denied|access is denied|os error 13\b|operation not permitted/i.test(text))
    return make(`8ball isn't allowed to ${op === "open" ? "read" : "write"} ${name}.`, `Check the file's permissions, or ${op === "open" ? "copy it somewhere you own" : "save to a folder you own"}. ${op === "open" ? "" : "Your changes are still in the app."}`.trim());
  if (/no space left|disk full|quota|os error (28|112)\b/i.test(text))
    return make("The disk is full.", `Free some space, or save to another drive. Your changes are still in the app.`);
  if (/read-only file system|os error 30\b/i.test(text))
    return make(`${name} is in a read-only location.`, `${elsewhere} Your changes are still in the app.`);
  if (/used by another process|resource busy|os error 16\b/i.test(text))
    return make(`${name} is in use by another program.`, "Close it there (or let your sync client finish), then try again.");
  if (/is a directory|os error 21\b/i.test(text)) return make(`${name} is a folder, not a file.`, elsewhere);
  if (/passphrase/i.test(text)) return make(`${name} needs its passphrase.`, "Try again and enter the passphrase it was saved with.");
  const done = { open: "open", save: "save", export: "export" }[op];
  return make(`Couldn't ${done} ${name}.`, `${op === "open" ? "Try again, or choose another file." : "Try again, or choose another location."}${op === "open" ? "" : " Your changes are still in the app."}`);
}

const SECTION_NAMES: Record<string, string> = {
  inputs: "input", assumptions: "assumption", formulas: "formula", outputs: "output", decisions: "decision", data: "data entry",
  forecasts: "forecast", correlations: "correlations", settings: "settings", optimize: "optimization", timeline: "timeline",
  decision_tree: "decision tree", scenarios: "scenario",
};
/** Where a problem is, in words: `assumptions.cost.dist.sd` → "assumption cost (dist.sd)". */
export function describeLocation(path: string): string {
  const [section, name, ...rest] = path.split(".");
  if (!(section in SECTION_NAMES)) return path;
  return `${SECTION_NAMES[section]}${name ? ` ${name}` : ""}${rest.length ? ` (${rest.join(".")})` : ""}`;
}

const capitalize = (t: string) => t.charAt(0).toUpperCase() + t.slice(1);

/** A failed web request (data source, shared model, AI endpoint), from the words of its low-level error. */
function explainNetwork(what: string, text: string, details: string): Explained {
  const make = (message: string, next: string, retry = true): Explained => ({ message, next, retry, details });
  if (/timed? ?out|timeout/i.test(text)) return make(`${what} didn't answer in time.`, "Check your internet connection and try again. The service may be busy or down.");
  if (/HTTP 40[13]\b|unauthori[sz]ed|forbidden|invalid (api )?key/i.test(text)) return make(`${what} didn't accept the request (not authorized).`, "Check the API key or token for it, then try again.");
  if (/HTTP 404\b|not found/i.test(text)) return make(`${what} doesn't have what was asked for.`, "Check the series id, symbol or address for typos.", false);
  if (/HTTP 429\b|rate limit|too many requests/i.test(text)) return make(`${what} is limiting requests.`, "Wait a minute, then try again.");
  if (/HTTP 5\d\d\b/.test(text)) return make(`${what} had a problem on its own side.`, "Try again later.");
  if (/dns|lookup|resolve|refused|connect|unreachable|network|offline|os error (61|111|10061)/i.test(text)) return make(`Couldn't reach ${what.toLowerCase()}.`, "Check your internet connection, or that the server address is right and it is running, then try again.");
  return make(`The request to ${what.toLowerCase()} failed.`, "Try again; if it keeps failing, see Details.");
}

/**
 * Engine and connector error text in plain language: what happened and what to do first, the raw text
 * under Details. Text that is already plain (and has no code or address in it) is shown as it is.
 */
export function explainError(raw: string): Explained {
  const text = raw.replace(/^(Error:\s*)+/, "").trim();
  // Validation failures: "E005 assumptions.x.dist.sd: message", one per line.
  const lines = text.split("\n");
  const found = lines.map((l) => /^[EW]\d{3} (\S+): (.*)$/.exec(l));
  if (found.length && found.every(Boolean)) {
    return {
      message: found.map((m) => `${capitalize(describeLocation(m![1]))}: ${m![2]}`).join("\n"),
      next: "Fix it in the Sheet or the YAML tab, then run again.",
      details: text,
    };
  }
  // Unanchored: refreshing a data entry prefixes it ("data.visits: request to … failed: …").
  const request = /request to (\S+) failed: ([\s\S]*)$/.exec(text);
  if (request) return explainNetwork("The data source", request[2], text);
  const key = /([^:]+?) needs an API key/.exec(text);
  if (key) return { message: `${key[1].trim()} needs an API key.`, next: "Get the free key from the source's website (the address is in Details), save it in 8ball's credential store or set it as an environment variable, then try again.", retry: true, details: text };
  if (/^credential store:/.test(text)) return { message: "8ball couldn't read your saved credentials.", next: "Check that 8ball may use your system keychain, or set the key as an environment variable.", retry: true, details: text };
  const ai = /^could not reach the model at \S+: ([\s\S]*)$/.exec(text);
  if (ai) return { message: "Couldn't reach the AI model.", next: "Check that its server is running and the address in the assistant settings is right, then try again.", retry: true, details: text };
  const shared = /^https?:\/\/\S+?: ([\s\S]*)$/.exec(text);
  if (shared) return explainNetwork("The shared model", shared[1], text);
  const file = /^cannot read (.+?): ([\s\S]*)$/.exec(text);
  if (file) {
    const name = baseName(file[1]);
    const make = (message: string, next: string): Explained => ({ message, next, details: text });
    if (/no such file|not found|os error (2|3)\b|cannot find/i.test(file[2])) return make(`${name} isn't there any more.`, "Check the file path, then try again.");
    if (/permission denied|access is denied|os error 13\b/i.test(file[2])) return make(`8ball isn't allowed to read ${name}.`, "Check the file's permissions, or use a copy you own.");
    return make(`Couldn't read ${name}.`, "Check that the file is where the model says, and that it is not open in another program.");
  }
  if (/^line \d+ column \d+:/.test(text)) return { message: "The model text isn't valid YAML.", next: "Fix it in the YAML tab; the problems list shows where.", details: text };
  // Anything else that still carries an address would show a raw URL as its main message.
  if (/https?:\/\/\S+/.test(text)) return explainNetwork("The service", text, text);
  return { message: text };
}
