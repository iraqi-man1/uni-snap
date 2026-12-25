# COMPONENT-INVENTORY: every UniArchive UI element and where it lives in the Blueprint

Status: **ported** = in the Blueprint and type-checked. **pending** = not in the Blueprint yet. **engine** = the UI is ported, but the platform code stays in the app (behind an interface).

## Shared controls (`src/components/ui/` in UniArchive)

| UniArchive | Blueprint file | Status |
|---|---|---|
| Button (5 variants, 4 sizes) | `UI-COMPONENTS/button.tsx` | ported |
| Badge | `UI-COMPONENTS/badge.tsx` | ported |
| Card, card header, page header, page wrapper | `UI-COMPONENTS/card.tsx` | ported |
| Dialog (default and wide) | `UI-COMPONENTS/dialog.tsx` | ported |
| Popover | `UI-COMPONENTS/popover.tsx` | ported |
| Select (type-ahead, search) | `UI-COMPONENTS/select.tsx` | ported |
| Combobox and tag input | `UI-COMPONENTS/combobox.tsx` | ported |
| Date picker | `UI-COMPONENTS/datepicker.tsx` | ported |
| Input, textarea, field | `UI-COMPONENTS/input.tsx` | ported |
| Checkbox, radio, switch, segmented control, slider | `UI-COMPONENTS/toggles.tsx` | ported |
| Colour swatches | `UI-COMPONENTS/swatches.tsx` | ported |
| − n + stepper and row label | `UI-COMPONENTS/stepper.tsx` | ported |
| Empty state and its illustration | `UI-COMPONENTS/empty.tsx` | ported |
| Skeleton | `UI-COMPONENTS/skeleton.tsx` | ported |
| PDF viewer | `UI-COMPONENTS/pdf-viewer.tsx` | ported (needs the app's PDF.js worker) |
| Full-page file drop and overlay | `UI-COMPONENTS/file-drop.tsx` | ported |
| Data table with column picker, keyboard, menu | `UI-COMPONENTS/data-table.tsx` | ported |
| Floating bulk-action bar | `UI-COMPONENTS/selection-bar.tsx` | ported |
| "Show more" pager | `UI-COMPONENTS/selection-bar.tsx` (`LoadMore`) | ported |

## Scan and print (`src/components/`)

| UniArchive | Blueprint file | Status |
|---|---|---|
| Scan window (scanner, source, colour, dpi, paper, brightness, contrast, name, OCR, page review) | `UI-COMPONENTS/scan/scan-dialog.tsx` | engine (scanner code stays in the app) |
| Scan illustration | `UI-COMPONENTS/scan/scan-dialog.tsx` (`ScanIllustration`) | ported |
| Print window (printer, copies, collate, pages, layout, colour, paper, duplex, more settings, live preview) | `UI-COMPONENTS/print/print-dialog.tsx` | engine (printer code stays in the app) |
| Paper table, margins, sheet and range maths | `UI-COMPONENTS/print/types.ts` | ported |

## Navigation and shell (`src/components/shell/`)

| UniArchive | Blueprint file | Status |
|---|---|---|
| Top bar (with overflow levels) | `NAVIGATION/Nav.tsx` (`TopBar`) | ported |
| Side bar (start or end, resizable, mini) | `NAVIGATION/Nav.tsx` (`SideBar`) | ported |
| Dock with magnification | `NAVIGATION/Nav.tsx` (`Dock`) | ported (bottom-position bug open, see below) |
| Auto-hide edge wrapper | `NAVIGATION/Nav.tsx` (`AutoHide`) | ported |
| Destination buttons, arrange mode, Done, hint | `NAVIGATION/Nav.tsx` (`NavButton`, `DoneButton`, `ArrangeHint`) | ported |
| Theme toggle | `NAVIGATION/Nav.tsx` (`ThemeIcon`, `toggleTheme`) | ported |
| Update button in the bar | `NAVIGATION/Nav.tsx` (`UpdateButton`) | ported |
| Title bar (desktop) | `NAVIGATION/Nav.tsx` (`TitleBar`) | ported |
| Window buttons | `NAVIGATION/Nav.tsx` (`WindowButtons`) | ported |
| Navigation model, badges, long press, FLIP, pill | `NAVIGATION/nav-model.tsx` | ported |
| Shell frame, global shortcuts, two-finger swipe, focus mode | `NAVIGATION/shell.tsx` | ported |
| Command palette (Ctrl K) | `NAVIGATION/palette.tsx` (`CommandPalette`) | ported |
| Shortcut sheet (?) | `NAVIGATION/palette.tsx` (`ShortcutsPanel`) | ported |
| Toasts, confirm, context menu, tooltips, job bar, zoom indicator, celebration | `SHARED-SYSTEMS/overlays.tsx` and `services.ts` | ported |

## Pages (`src/pages/`)

| UniArchive | Blueprint | Status |
|---|---|---|
| Settings page (appearance, language, navigation, shortcuts, updates) | `SETTINGS/SettingsPanel.tsx` | ported (the document-specific settings stay in the app) |
| Updates page | `GITHUB-UPDATER/UpdatesPanel.tsx` | ported |
| Shared page helpers: status badge, due label, document table, drop overlay, document icon | `UI-COMPONENTS/data-table.tsx`, `file-drop.tsx`, `badge.tsx`, `selection-bar.tsx` | ported in general form. The document-specific cells (star, status and due, OCR match highlight) stay in the app and are pending as an example. |
| Dashboard (stat cards, overdue list, recent activity) | — | **pending** |
| Document page (fields, attachments, OCR panel, history, print and scan entry points) | — | **pending** |
| Documents page (list, filters, saved views, export) | — | **pending** |
| More pages (the remaining app sections) | — | **pending** |
| Setup pages (first-run wizard) | — | **pending** |

## Known open items

- The navigation dock shows the top bar after a reload when the saved position is "bottom" (seen in a screenshot test). Not fixed yet.
- The pages marked pending are the largest remaining part; until they are ported, an AI built from this Blueprint can reproduce every control and layout, but not UniArchive's exact screens.
- Platform engines (scanner, printer, OCR, file save) are documented as interfaces; their reference code is not yet in `EXAMPLES/`.
