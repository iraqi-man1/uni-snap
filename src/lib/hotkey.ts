/** Reading a hotkey from the keyboard. Keep the rules in step with src-tauri/core/src/config.rs. */
type KeyInfo = Pick<KeyboardEvent, "code" | "ctrlKey" | "altKey" | "shiftKey" | "metaKey">;

const FREE = /^(F([1-9]|1\d|2[0-4])|PrintScreen)$/;
const NEEDS_MODIFIER = /^(Key[A-Z]|Digit\d|Space|Insert|Home|End|PageUp|PageDown)$/;
const MODIFIER = /^(Control|Alt|Shift|Meta)(Left|Right)$/;

/** The keys as text ("Ctrl+Alt+KeyS"), "invalid", or null while only modifiers are held. */
export function hotkeyFrom(e: KeyInfo): string | "invalid" | null {
  if (MODIFIER.test(e.code)) return null;
  if (e.metaKey) return "invalid"; // Windows keeps the Win key for itself
  if (!FREE.test(e.code) && !(NEEDS_MODIFIER.test(e.code) && (e.ctrlKey || e.altKey))) return "invalid";
  return [e.ctrlKey && "Ctrl", e.altKey && "Alt", e.shiftKey && "Shift", e.code].filter(Boolean).join("+");
}

/** "Ctrl+Alt+KeyS" becomes ["Ctrl", "Alt", "S"]. */
export function hotkeyLabels(keys: string): string[] {
  return keys.split("+").map((k) => k.replace(/^(Key|Digit)/, "").replace(/([a-z])([A-Z])/g, "$1 $2"));
}
