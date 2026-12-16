/** Push a text snapshot on an undo or redo stack, dropping the oldest while there are too many or too many characters. */
export function pushSnapshot(stack: string[], text: string, maxCount = 200, maxChars = 20_000_000): void {
  stack.push(text);
  // shortcut: counts UTF-16 units, not bytes, and always keeps the newest snapshot; upgrade if models carry bulk multi-byte data.
  let total = stack.reduce((n, t) => n + t.length, 0);
  while (stack.length > 1 && (stack.length > maxCount || total > maxChars)) total -= stack.shift()!.length;
}
