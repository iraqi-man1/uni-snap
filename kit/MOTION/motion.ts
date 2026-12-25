/** Motion helpers. The CSS lives in motion.css. */
import { usePrefs } from "@blueprint/settings/prefs";
import { prefersReducedMotion } from "@blueprint/themes/theme";

/** True when the app or the OS asks for less motion. Check it before any JavaScript animation. */
export function reduceMotion(): boolean {
  return prefersReducedMotion(usePrefs.getState().motion);
}

/**
 * Run a DOM change inside a View Transition when the browser supports it and motion is allowed.
 * Use it for moving a whole region (for example the navigation bar), not for every state change.
 */
export function withViewTransition(change: () => void) {
  const d = document as Document & { startViewTransition?: (cb: () => void) => unknown };
  if (!d.startViewTransition || reduceMotion()) return change();
  d.startViewTransition(change);
}
