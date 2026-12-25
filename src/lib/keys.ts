/** Capture shortcuts. */
export type CaptureAction = "cancel" | "copy" | "save";
type KeyInfo = Pick<KeyboardEvent, "key" | "code" | "ctrlKey" | "altKey" | "shiftKey" | "metaKey" | "repeat" | "isComposing">;

/**
 * The Latin letter of a key. On an Arabic layout the S key reports "س", so the physical key
 * decides there; on Latin layouts such as AZERTY the printed letter does.
 */
export function letterOf(e: Pick<KeyboardEvent, "key" | "code">): string {
  return /^[a-z]$/i.test(e.key) ? e.key.toLowerCase() : /^Key[A-Z]$/.test(e.code) ? e.code[3].toLowerCase() : "";
}

export function captureAction(e: KeyInfo): CaptureAction | null {
  if (e.repeat || e.isComposing || e.altKey || e.metaKey || e.shiftKey) return null;
  if (e.ctrlKey) return letterOf(e) === "s" ? "save" : null;
  return e.key === "Escape" ? "cancel" : e.key === "Enter" ? "copy" : null;
}
