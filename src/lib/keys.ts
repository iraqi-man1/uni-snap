/** Capture shortcuts. */
export type CaptureAction = "cancel" | "copy" | "save" | "undo" | "redo" | "delete";
type KeyInfo = Pick<KeyboardEvent, "key" | "code" | "ctrlKey" | "altKey" | "shiftKey" | "metaKey" | "repeat" | "isComposing">;

/**
 * The Latin letter of a key. On an Arabic layout the S key reports "س", so the physical key
 * decides there; on Latin layouts such as AZERTY the printed letter does.
 */
export function letterOf(e: Pick<KeyboardEvent, "key" | "code">): string {
  return /^[a-z]$/i.test(e.key) ? e.key.toLowerCase() : /^Key[A-Z]$/.test(e.code) ? e.code[3].toLowerCase() : "";
}

export function captureAction(e: KeyInfo): CaptureAction | null {
  if (e.isComposing || e.altKey || e.metaKey || e.shiftKey) return null;
  if (e.ctrlKey) {
    const letter = letterOf(e);
    if (letter === "z") return "undo"; // holding the key repeats these two
    if (letter === "y") return "redo";
    return letter === "s" && !e.repeat ? "save" : null;
  }
  if (e.repeat) return null;
  return e.key === "Escape" ? "cancel" : e.key === "Enter" ? "copy" : e.key === "Delete" ? "delete" : null;
}

/**
 * While text is typed, every key belongs to the text. This only names the browser's own shortcuts
 * (save, print, reload, find) that must do nothing.
 */
export function blockedWhileTyping(e: KeyInfo): boolean {
  if (/^F\d+$/.test(e.key)) return true;
  return e.ctrlKey && !e.altKey && /^[a-z]$/.test(letterOf(e)) && !"acvxyz".includes(letterOf(e));
}
