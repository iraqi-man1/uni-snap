<p align="center"><img src="docs/assets/icon.png" width="96" alt=""></p>

<h1 align="center">Uni Snap</h1>
<p align="center">Capture part of the screen and annotate it.<br>التقط جزءاً من الشاشة وأضف ملاحظاتك.</p>

---

Uni Snap is a small Windows tray app (Windows 10 version 1703 or later), written completely in Rust. It draws with Direct2D and DirectWrite, the drawing and text functions of Windows itself, so it needs no browser engine and no framework.

Everything stays on the device: no uploads, accounts or telemetry. A screenshot reaches the disk only when you save it. The only network use is the updater, which asks GitHub for new versions and is off until you turn it on in Settings. It starts with Windows unless you turn that off.

| Key | Action |
|---|---|
| Ctrl+Alt+S | Start a capture, or end the open one (can be changed in Settings) |
| Enter | Copy |
| Click a window | Select it, instead of dragging an area |
| Enter, before an area is selected | Take the last area again |
| Ctrl+S | Save as PNG |
| Ctrl+Shift+S | Save straight into the folder chosen in Settings |
| G, or the "Save & next" button | Save the capture for the guide and go on to the next |
| + and - | Change the number of the selected step |
| O | Copy the text in the image (Arabic needs the Arabic language in Windows) |
| L | Long capture: scrolls the page and joins it into one image (Esc stops) |
| Ctrl+P | Pin the image on top of all windows (Esc closes it) |
| V A T R H N P C | Select, arrow, text, rectangle, highlighter, number, pixelate, cover |
| Arrow keys (Shift: 10 pixels) | Move the selected object, or the area |
| Esc | Drop the drag in progress, or close the capture (asks first) |
| Ctrl+Z, Ctrl+Y | Undo, redo |
| Delete | Remove the selected object |
| Tab, Space | Move through the toolbar and press a button |
| Shift while dragging an arrow end | Snap to 15 degree steps |
| Double-click a text | Edit it. Enter adds a line; Esc or a click outside ends typing |
| Double-click the middle handle | Make the arrow straight |

## Guides

Press G instead of Enter to add a capture to the guide, and go on with the next one. Step numbers continue, and the captures saved so far are shown on screen. The tray menu opens the guide, where every step can have a number of your own, a title, a note and a link. It exports to PDF, to one HTML file with the images inside, or to one long image.

A guide lives in memory until you export it. Exports hold the finished images only: what you covered or pixelated is not in them. PDF text is drawn as an image, so it cannot be selected there; HTML has real text.

## Development

```bash
cargo run                                   # on Windows
cargo test -p snap-core                     # all logic, on any system
cargo test --workspace                      # on Windows: also screen reading and clipboard
cargo test --release --test e2e -- --run out  # drives the real app; use a test machine
```

| Path | What |
|---|---|
| `core/` | Everything that needs no Windows: arrow geometry, spring, objects, editing, text model, undo, pixelation, layout, settings, texts in both languages. |
| `app/src/gfx.rs`, `draw.rs` | Direct2D and DirectWrite, and how objects are drawn. Screen and export use the same code. |
| `app/src/overlay.rs`, `settings.rs` | The frozen screen, and the settings window. |
| `app/src/main.rs` | The message loop, hotkey, tray and what happens when. |
| `app/tests/e2e.rs` | The test that drives the finished program. |
| `installer/UniSnap.nsi` | The installer (NSIS). |

Positions are physical pixels everywhere. Each monitor has its own window at its own scale, and exports are cut from the original image, so display scaling cannot change them.

## Releasing

1. Change `version` in `Cargo.toml`, and add a `## vX.Y.Z` section to `CHANGELOG.md`.
2. Merge to the default branch, then start the "Test and build" workflow by hand. After all tests pass it publishes the installer with `SHA256SUMS.txt`.

Every other run only keeps the installer as a build artifact. The updater reads `REPO` in `app/src/update.rs` and needs that repository to be public.
