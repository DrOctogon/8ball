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
  if (/permission denied|access is denied|os error (5|13)\b|operation not permitted/i.test(text))
    return make(`8ball isn't allowed to ${op === "open" ? "read" : "write"} ${name}.`, `Check the file's permissions, or ${op === "open" ? "copy it somewhere you own" : "save to a folder you own"}. ${op === "open" ? "" : "Your changes are still in the app."}`.trim());
  if (/no space left|disk full|quota|os error (28|112)\b/i.test(text))
    return make("The disk is full.", `Free some space, or save to another drive. Your changes are still in the app.`);
  if (/read-only file system|os error (30|19)\b/i.test(text))
    return make(`${name} is in a read-only location.`, `${elsewhere} Your changes are still in the app.`);
  if (/used by another process|resource busy|os error (16|32)\b/i.test(text))
    return make(`${name} is in use by another program.`, "Close it there (or let your sync client finish), then try again.");
  if (/is a directory|os error 21\b/i.test(text)) return make(`${name} is a folder, not a file.`, elsewhere);
  if (/passphrase/i.test(text)) return make(`${name} needs its passphrase.`, "Try again and enter the passphrase it was saved with.");
  const done = { open: "open", save: "save", export: "export" }[op];
  return make(`Couldn't ${done} ${name}.`, `${op === "open" ? "Try again, or choose another file." : "Try again, or choose another location."}${op === "open" ? "" : " Your changes are still in the app."}`);
}
