# THEMES

`theme.ts` is the theme engine. It has no dependency on the app or the store.

## What it does

- **Accent presets.** `DEFAULT_ACCENTS` holds green, blue, orange and graphite, with the same values as UniArchive. Each has a light and a dark tone. `setAccentPresets(list)` replaces them for your app. `accentCss()` turns the list into CSS, and `ensureAccentStyles()` injects it into `<style id="kit-accents">`.
- **Resolution.** `resolveTheme('system')` follows the OS. `prefersReducedMotion('system')` checks the OS motion setting too.
- **Writing to the page.** `applyVisualPrefs(prefs, { fade: true })` sets `data-theme`, `data-accent`, `data-navtone`, `data-backdrop`, `data-density`, `data-motion`, `lang`, `dir` and the zoom on `<html>`. With `fade`, a theme change runs as one View Transition crossfade.
- **System changes.** `watchSystemTheme(cb)` tells you when the OS switches light and dark.

## Configure accents for an app

```ts
import { setAccentPresets, DEFAULT_ACCENTS } from "@blueprint/themes/theme";

setAccentPresets([
  ...DEFAULT_ACCENTS.filter((a) => a.id === "green"),
  { id: "plum", label: "برقوقي", swatch: "#7a2e6b",
    light: { accent: "#7a2e6b", hover: "#692760", strong: "#4f1d4b", soft: "#f3e5f0", onDark: "#e0a6d3", fg: "#fff" },
    dark:  { accent: "#d58ac4", hover: "#e09bd2", strong: "#eab8de", soft: "#3a1f35", onDark: "#e0a6d3", fg: "#22091f" } },
]);
```

The first accent is the fallback when a stored preference no longer exists.
