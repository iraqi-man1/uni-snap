/**
 * App identity. Every shared module reads from here, so no app name, repository or storage key is
 * hard-coded in the kit.
 *
 * Call configureKit() ONCE, in app.config.ts, and import that file FIRST in main.tsx. The settings
 * store reads `storagePrefix` when it is created, so the order matters (see AI-INSTRUCTIONS.md).
 */

export interface KitConfig {
  /** Display name, Arabic and English. */
  appName: { ar: string; en: string };
  /** Version shown in the UI. Usually imported from package.json. */
  appVersion: string;
  /** Prefix for every localStorage key, e.g. "uniarchive." Each app must use its own. */
  storagePrefix: string;
  /** GitHub "owner/name" for the in-app updater. null disables update checks. */
  repo: string | null;
  /** Folder name used for exported files (Documents/<exportFolder>). */
  exportFolder: string;
  /** Default value of the "check for updates automatically" setting. */
  autoUpdateCheck: boolean;
}

export const kit: KitConfig = {
  appName: { ar: "تطبيقي", en: "My App" },
  appVersion: "0.0.0",
  storagePrefix: "app.",
  repo: null,
  exportFolder: "MyApp",
  autoUpdateCheck: true,
};

/** Modules that must re-read their settings once the identity is known (the settings store does). */
const configured: (() => void)[] = [];
export function onKitConfigured(fn: () => void) {
  configured.push(fn);
}

export function configureKit(patch: Partial<KitConfig>) {
  Object.assign(kit, patch);
  for (const fn of configured) fn();
}
