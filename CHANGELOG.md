# Changelog

## v0.14.0
- Uni Snap asks before it closes a capture, deletes something or closes a pinned image. Esc twice in a row never loses a capture. This can be turned off in Settings.
- "Save & next": saves the capture and gets out of the way. Go to the next place, press the hotkey, and go on. The captures saved so far are shown at the top of the screen.
- Steps of a guide number themselves, or you write your own numbers. The keys + and - change a number circle.

## v0.13.0
- Copy the text in an image (O), read on this computer without the internet. Arabic needs the Arabic language installed in Windows.
- Long captures (L): Uni Snap scrolls the page and joins it into one image.
- Copying no longer fails when another program is using the clipboard at that moment.

## v0.12.0
- Guides: press G to collect captures into a guide. Step numbers continue from one capture to the next.
- In the guide window, give every step a title, a note and a link, change the order, or edit a capture again.
- Export a guide as PDF or as one HTML file, both with links that can be clicked, or as one long image.

## v0.11.0
- Click a window to select it. Enter, or "Capture last area again" in the tray menu, repeats the last area.
- New tools: cover something completely with one colour, and numbered steps that count up.
- A magnifier with the exact position and colour while you select.
- Every tool has a key (V, A, T, R, H, N, P, C). Arrow keys move the area or the selected object.
- Quick save (Ctrl+Shift+S) into a folder of your choice, and pin an image on top of all windows (Ctrl+P).

## v0.10.0
- Rewritten completely in Rust, drawn with Direct2D and DirectWrite. It no longer needs WebView2.
- Everything works as before, with the same hotkey, language and settings folder.

## v0.9.0
- First version of Uni Snap: a tray app that freezes the screen, lets you select an area, annotate it, and copy or save it as PNG.
- Annotations: curved arrows, text in Arabic and English, rectangle, highlighter and pixelate, with undo and redo.
- Starts with Windows (can be turned off).
- Settings: capture shortcut, Arabic or English, light, dark or system theme, and updates (off until you turn them on).
