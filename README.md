<p align="center"><img src="docs/assets/icon.png" width="96" alt=""></p>

<h1 align="center">Uni Snap</h1>
<p align="center">Capture part of the screen and annotate it.<br>التقط جزءاً من الشاشة وأضف ملاحظاتك.</p>

---

Uni Snap is a Windows tray app (Tauri 2 + React) built on the Ali App Blueprint. It starts with Windows unless you turn that off. Everything stays on the device: no uploads, accounts or telemetry. A screenshot reaches the disk only when you save it. The only network use is the updater, which asks GitHub for new versions and is off until you turn it on in Settings.

| Key | Action |
|---|---|
| Ctrl+Alt+S | Start a capture, or end the open one (can be changed in Settings) |
| Enter | Copy |
| Ctrl+S | Save as PNG |
| Esc | Drop the drag in progress, or cancel the capture |
| Ctrl+Z, Ctrl+Y | Undo, redo |
| Delete | Remove the selected object |
| Shift while dragging an arrow end | Snap to 15 degree steps |
| Double-click a text | Edit it. Enter adds a line; Esc or a click outside ends typing |
| Double-click the middle handle | Make the arrow straight |

## Development

```bash
npm install
npm run dev          # browser preview at http://localhost:1440/?view=overlay
npx tauri dev        # the desktop app (Windows)
```

```bash
npm run typecheck && npm test
npm run check:overlay                     # the pages in Chromium at 100% to 200% (needs Playwright)
(cd src-tauri && cargo test --workspace)  # Windows; on other systems: cd src-tauri/core && cargo test
python tests/windows_e2e.py src-tauri/target/release/uni-snap.exe out   # real app, test machine only
```

| Path | What |
|---|---|
| `src/lib/` | Pure logic: coordinates, selection, placement, keys. `native.ts` is the bridge to the app. |
| `src/annotate/` | Annotation objects, arrow geometry, spring, text layout, pixelation, history, drawing, and the canvas that ties them together. |
| `src/overlay/`, `src/settings/` | The frozen screen, and the settings window. |
| `src-tauri/core/` | Pure Rust: rectangles, cropping, PNG, configuration. Runs on any OS. |
| `src-tauri/src/` | Windows: screen reading, overlay windows, hotkey, tray, clipboard and files. |
| `kit/` | The vendored Blueprint. Do not edit app code into it. |

Positions are physical pixels everywhere except when drawing (`src/lib/coords.ts`). Rust keeps the original image and crops it; with annotations, the page draws them on the same original pixels. Display scaling cannot change an export.

## Releasing

1. `npm run bump X.Y.Z`, and add a `## vX.Y.Z` section to `CHANGELOG.md`.
2. Merge to the default branch, then start the "Test and build" workflow by hand. After all tests pass it publishes the installers with `SHA256SUMS.txt`.

Every other run only keeps the installers as a build artifact. The updater reads `repo` in `src/app.config.ts` and needs that repository to be public.
