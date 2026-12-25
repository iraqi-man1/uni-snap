# SHARED-SYSTEMS

The services every app needs. None of them knows about any particular app.

| File | Provides |
|---|---|
| `config.ts` | `configureKit()`: app name, version, storage prefix, update repository, export folder. |
| `utils.ts` | `cn`, `uid`, `clamp`, `sleep`, dates (`todayISO`, `daysBetween`), `formatBytes`, `normalize` (Arabic-aware search). |
| `i18n.ts` | `useT()`, `t()`, `registerMessages()`, date and number formatting. Arabic and English for every key. |
| `services.ts` | `toast`, `confirmDialog`, `openMenu`, `useJobs` (background jobs with progress and cancel), `useOverlay`. |
| `native.ts` | Tauri bridge: window controls, `saveExport`, `openUrl` (https only), `pickFiles`. Works in the browser too. |
| `overlays.tsx` | `OverlayHost`: toaster, confirm dialog, context menu, tooltips, job bar, zoom indicator, celebration. Mount once. |
| `lifecycle.ts` | `hideSplash()`: removes the opening splash once the first screen is ready. |

## Rules

- Show feedback with `toast.success`, `toast.error` or `toast.info`. Do not use `alert`.
- Ask before a destructive action with `confirmDialog({ danger: true, ... })`. Add `typeToConfirm` for very large deletes.
- Run any task longer than about a second through `useJobs`, so the user sees progress and can cancel.
- All visible text goes through `t()` or `useT()`, with keys registered in both `ar` and `en`.
