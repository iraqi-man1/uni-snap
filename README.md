<p align="center"><img src="docs/assets/icon.png" width="96" alt=""></p>

<h1 align="center">Uni Snap</h1>
<p align="center">Capture part of the screen and annotate it.<br>التقط جزءاً من الشاشة وأضف ملاحظاتك.</p>

---

Uni Snap is a Windows tray app (Tauri 2 + React) built on the Ali App Blueprint. Everything stays on the device: no uploads, accounts or telemetry. A screenshot reaches the disk only when you save it.

**Status:** phase 3 of 4 (capture, all annotation tools, undo and redo).

| Key | Action |
|---|---|
| Ctrl+Alt+S | Start a capture, or end the open one (can be changed from the tray) |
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
npm run check:overlay                     # the overlay in Chromium at 100% to 200% (needs Playwright)
(cd src-tauri && cargo test --workspace)  # Windows; on other systems: cd src-tauri/core && cargo test
python tests/windows_e2e.py src-tauri/target/release/uni-snap.exe out   # real app, test machine only
```

| Path | What |
|---|---|
| `src/lib/` | Pure logic: coordinates, selection, placement, keys. `native.ts` is the bridge to the app. |
| `src/annotate/` | Annotation objects, arrow geometry, spring, text layout, pixelation, history, drawing, and the canvas that ties them together. |
| `src/overlay/`, `src/shortcut/` | The frozen screen, and the hotkey window. |
| `src-tauri/core/` | Pure Rust: rectangles, cropping, PNG, configuration. Runs on any OS. |
| `src-tauri/src/` | Windows: screen reading, overlay windows, hotkey, tray, clipboard and files. |
| `kit/` | The vendored Blueprint. Do not edit app code into it. |

Positions are physical pixels everywhere except when drawing (`src/lib/coords.ts`). Rust keeps the original image and crops it; with annotations, the page draws them on the same original pixels. Display scaling cannot change an export.
