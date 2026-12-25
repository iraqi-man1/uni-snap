# DESIGN-SPEC: the look every app shares

Every value here is taken from the code. If the code and this file disagree, the code wins and this file must be fixed.

## Fonts

| Use | Family | File |
|---|---|---|
| Body, everything by default | IBM Plex Sans Arabic (400, 500, 600, 700) | `DESIGN-SYSTEM/fonts.css` |
| Headings (`font-display`) | Noto Kufi Arabic (600, 700) | `DESIGN-SYSTEM/fonts.css` |

Both are bundled (`@fontsource`), so they work offline. Base size is 13.5 px, with antialiasing on. Numbers in tables and badges use `tabular` (tabular figures). Numbers are Western digits in data and the UI language's month names in dates (`fmtDate`).

Common text sizes: page title 22 px bold (`PageHeader`), card title 14.5 px semibold, body 13.5 px, helper text 12–12.5 px in `text-muted`, badge 10.5–11.5 px, and small labels 11.5 px.

## Colours (tokens only)

| Token | Use |
|---|---|
| `bg`, `canvas` | Window background and the preview area. |
| `surface`, `surface-2` | Cards, dialogs, inputs (`surface`), and hover or group backgrounds (`surface-2`). |
| `border`, `border-strong` | Hairlines and input borders. |
| `fg`, `muted` | Main text and secondary text. |
| `accent`, `accent-hover`, `accent-strong`, `accent-soft`, `accent-fg` | The main colour: primary buttons, active states, focus. |
| `sidebar`, `sidebar-2`, `sidebar-fg`, `sidebar-muted`, `sidebar-strong` | The navigation bar. Its tone follows `navTone` (dark, light, or accent). |
| `success`, `warning`, `danger` (+ `-soft`) | Status. Danger is for destructive actions. |
| `ring` | Focus ring (2 px). |

Accent presets (`THEMES/theme.ts`): **green** `#2e7d57` (default), **blue** `#2b5fb3`, **orange** `#c25e10`, **graphite** `#4a5363`. The user picks one in Settings. Components never choose a colour themselves.

Light and dark: `data-theme` on `<html>`. "System" follows the operating system.

## Shape

| Element | Radius |
|---|---|
| Badges, chips | full (pill) |
| Buttons, inputs, selects, small controls | 6 px (`rounded-md`) |
| Cards, dialogs, popups | 8–12 px (`rounded-lg` to `rounded-xl`) |
| Dock | 22 px |
| Icons in tiles and marks | 22% of the size |

Borders are 1 px. Shadows are soft and used only for floating things (dialogs, dock, palette, toasts, selection bar).

## Buttons (`UI-COMPONENTS/button.tsx`)

| Variant | Look | Use |
|---|---|---|
| `primary` | Accent fill, accent-foreground text | The one main action of a screen or dialog. |
| `secondary` (default) | Surface, strong border | Other actions, cancel-like buttons that still do something. |
| `ghost` | No border or fill, hover fill | Toolbars and row actions. |
| `subtle` | Soft accent fill, accent-strong text | Highlighted but not primary. |
| `danger` | Surface, red border and red text (red fill on hover) | Destructive actions. Always confirmed first. |

| Size | Height | Horizontal padding | Text |
|---|---|---|---|
| `sm` | 32 px | 12 px | 13 px |
| `md` (default) | 36 px | 16 px | 13.5 px |
| `lg` | 44 px | 20 px | 14.5 px |
| `icon` | 36 × 36 px | — | — |

Icons are 16 px. A `loading` button shows a spinning icon and cannot be clicked. Pressed: scale 0.97 in 120 ms. Disabled: 45% opacity, no pointer events. Focus: 2 px accent ring with a 1 px offset.

## Inputs

Height 36 px, 6 px radius, `border-strong/80` border, focus border becomes accent with a 2 px soft ring. Fields have a label above (`Field`), an optional hint, and an error line in danger colour. Selects open a popup list with type-ahead, and a search box appears when there are more than 8 options. The date picker's week starts on Saturday in Arabic and Monday in English.

## Motion (`MOTION/motion.css`)

| Effect | Timing |
|---|---|
| Press | 120 ms, scale 0.97 |
| Page enter (`u-page`) | fade and rise |
| Pop (new item, badge, toggle) | 380 ms, spring curve |
| Toast | in and out |
| Tooltip | 420 ms delay |
| Reorder glide (FLIP) | 260 ms |
| Theme change | 220 ms cross-fade (View Transition) |
| Nav bar move | 300–320 ms slide (View Transition) |
| Long press to arrange | 480 ms |
| Scan light sweep | 1.4 s loop |
| Easing | `--ease-out` cubic-bezier(0.22, 1, 0.36, 1), `--ease-spring` cubic-bezier(0.34, 1.4, 0.64, 1) |

With reduced motion (system setting or the app's own setting), all of these stop or become instant.

## Navigation (`NAVIGATION/`)

| Position | Size | Notes |
|---|---|---|
| Top bar | 56 px tall | Destinations, toolbar on the end side, window buttons pinned to the physical top-right. Overflow: labels fold to icons in 4 steps. |
| Side bar (start or end) | 240 px default, 180–320 px, mini 68 px | Resize by dragging the inner edge. Below 150 px it becomes mini. |
| Dock (bottom) | 44 px tiles, magnification up to 1.36× under the pointer | Rounded 22 px, floats above the page. |
| Auto-hide | Any of the above | Appears when the pointer reaches its edge. |

The active item has a gliding pill. Count badges are warning-coloured and pulse on change. Long-press a destination to enter arrange mode (drag to reorder, × to hide, Done to finish). Pinned destinations cannot be hidden.

Window buttons (desktop only): minimise, maximise, close, from left to right, always at the top-right corner. Close turns red on hover.

## Dialogs and popups

| Element | Size | Behaviour |
|---|---|---|
| Dialog (default) | 520 px wide | Title, body, footer with a hairline. Closes on Escape. |
| Dialog (wide) | 760 px wide | Two-column content, such as scan and print. |
| Scan window | up to 1080 px | Settings column 320 px, pages on the right. |
| Print window | up to 1020 px | Settings column 340 px, live preview on the right. |
| Command palette (Ctrl K) | 60 entries max | Search by label and keywords, arrow keys, Enter. |
| Context menu | at the pointer | Right-click on rows and nav items. |
| Toast | bottom | 3.5 s; errors 7 s; with an action 6 s; at most 5 at once. |
| Confirm | centred | Optional "type to confirm" for the most dangerous actions. |
| Job bar | bottom | Progress, time left, cancel. |

## Tables (`DataTable`)

Header row on `surface-2/60`, rows 40 px tall with a hairline, hover fill, and a selected row in accent-soft. Column picker per table (saved), sorting, keyboard rows (arrows, Enter, Space to select), right-click menu, bulk actions bar (`SelectionBar`), "show more" in batches of 200.

## Status badges

Warning (open), accent (in progress), success (done), neutral (archived), danger (overdue). Due dates: "due today" in warning, "overdue by N" in danger, otherwise muted.

## Language and direction

Arabic is the default and sets `dir="rtl"`. Layout uses logical properties, so English (LTR) mirrors correctly. Exceptions: the window buttons (always physical) and numbers and codes, which stay LTR.

## Splash

Shown before the app loads: the mark scales in with a halo, the name fades up, and a loading bar sweeps. It stays for at least 1.5 s and then fades out (`BRANDING/splash.html`).
