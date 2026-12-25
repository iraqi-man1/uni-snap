# ARCHITECTURE

## Folder map (the Blueprint root)

| Folder | Alias | What it holds |
|---|---|---|
| `DESIGN-SYSTEM/` | `@blueprint/design` | Fonts, tokens (colours, radii, shadows), the entry stylesheet `kit.css`. |
| `THEMES/` | `@blueprint/themes` | Theme types, the four accent presets, applying theme attributes to `<html>`. |
| `MOTION/` | `@blueprint/motion` | Animation classes (`u-*`), view transitions, reduced motion. |
| `UI-COMPONENTS/` | `@blueprint/ui` | Every reusable control. Feature folders: `scan/`, `print/`. |
| `NAVIGATION/` | `@blueprint/nav` | Top bar, side bar, dock, auto-hide, command palette, shortcuts, swipe. |
| `SETTINGS/` | `@blueprint/settings` | The preferences store and the Settings page. |
| `SHARED-SYSTEMS/` | `@blueprint/shared` | Config, i18n, utils, toasts, dialogs, menus, jobs, overlays, native bridge, splash. |
| `GITHUB-UPDATER/` | `@blueprint/updater` | Update store, Updates page, version helpers, Rust core and Tauri glue, release scripts and CI template. |
| `BRANDING/` | (none) | Splash template, logo rules, icon rendering input. |
| `APP-TEMPLATE/` | (none) | Starter app: Vite, TypeScript, Tauri skeleton. |
| `TESTS/` | (none) | Unit tests for the kit's pure logic. Run inside an app that has the kit in `kit/`. |
| `EXAMPLES/` | (none) | Reference apps (see `EXAMPLES/README.md`). |
| `DOCUMENTATION/` | (none) | Inventory, screens, extraction notes, API notes. |

## Aliases

The app's `vite.config.ts` and `tsconfig.json` map `@blueprint/<name>` to the kit folder. The kit folder is found by walking up from the app folder, or it is `./kit/` inside the app. Each alias also resolves its folder's `index.ts`, so `@blueprint/ui` and `@blueprint/ui/button` both work.

## Dependency direction (no cycles)

```
config, utils                       (no dependencies)
themes/theme.ts                     (DOM only)
settings/prefs                      (themes, config)
shared/i18n                         (prefs)
shared/services                     (pure state)
shared/native                       (i18n, services)
ui/*                                (utils, i18n, prefs)
ui/scan, ui/print                   (ui, services, i18n)
shared/overlays                     (ui, services, i18n)
nav/*                               (ui, prefs, services, updater)
updater                             (native, prefs, i18n)
settings/SettingsPanel              (nav, updater, ui)
```

A kit file never imports from the app. An app never imports from another app.

## Start-up order (main.tsx)

1. `import "./app.config"` first. It calls `configureKit()`. The settings store reads `storagePrefix` when it is created, so this must come before anything else.
2. Import the stylesheet (`index.css`: Tailwind, then `kit.css`).
3. `applyCurrent()` applies the saved theme, accent, density and language to `<html>`.
4. Render `<App />`.
5. `hideSplash()` after the first screen is ready (never before 1.5 s).
6. `scheduleAutoCheck()` for the updater (four seconds after start, every six hours, if enabled).

## Storage

Every saved value is `storagePrefix + key` in `localStorage`. Visual and navigation preferences live in `usePrefs`. App values use `getCustom` / `setCustom`. The Tauri side stores exports in `Documents/<exportFolder>/` and updates in the app data folder.

## Theme attributes on `<html>`

`lang`, `dir`, `data-theme` (light, dark), `data-accent` (green, blue, orange, graphite), `data-navtone` (dark, light, accent), `data-backdrop` (none, paper, dots, gradient), `data-density` (comfortable, medium, compact), `data-motion` (system, reduce). Changing a preference changes an attribute; CSS does the rest.

## Platform boundary

The kit never calls a platform API directly, except through `shared/native.ts` (which checks `isTauri`) and the updater's Tauri calls. Scanners, printers, OCR and document storage are passed to the UI as engine objects:

- `ScanEngine` (`UI-COMPONENTS/scan/types.ts`)
- `PrintEngine` (`UI-COMPONENTS/print/types.ts`)

The app implements them. In a plain browser, `available` is `false` and the dialogs show their desktop-only message.

## Rust side (desktop)

- `GITHUB-UPDATER/rust/core/`: pure update logic, tested on any OS (`cargo test`).
- `GITHUB-UPDATER/rust/tauri/updates.rs`: Tauri commands (copied into `src-tauri/src/`). Depends on `updater-core`.
- `APP-TEMPLATE/src-tauri/`: the app shell with `save_export` and the updater commands.
