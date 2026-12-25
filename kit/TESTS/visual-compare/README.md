# Visual compare: the kit against the original app, value by value

These tools open the same component in two running apps and compare what the browser computes for each element:
size, position, padding, margin, gap, font, line height, colours (as hex), border, radius and shadow.
They are how the kit was checked against UniArchive. Use them for every new app.

## Setup
- The original app (reference) runs on port 1431 with a page that renders the same specimens (`specimens.tmpl.tsx`).
  Replace `@@UI@@` with the original's UI path and `@@STEPPER@@` with its stepper module.
- The kit app runs on port 1430. Put `specimens.tmpl.tsx` in `src/spec/specimens.tsx` with `@@UI@@` = `@blueprint/ui`
  and `@@STEPPER@@` = `@blueprint/ui/stepper`.
- Copy `spec.html` to each app root and `spec-main.tsx` (or `nav-main.kit.tsx` for navigation) to `src/`.
  The kit's `nav-main.kit.tsx` imports `./app.config` first, so the kit's storage prefix applies.
- `spec-nav.html` writes the navigation preferences (`?pos=top|start|end|bottom&size=full|mini|auto`) before any module loads.

## Commands
```
node extract.cjs http://localhost:1431/spec.html ua.json             # light theme
node extract.cjs http://localhost:1430/spec.html kit.json
node extract.cjs http://localhost:1431/spec.html ua-dark.json dark   # dark theme
node compare.cjs ua.json kit.json                                    # element by element (same DOM structure)
node states.cjs http://localhost:1431/spec.html ua-states.json       # hover and keyboard focus
node compare-text.cjs ua-nav-top-full.json kit-nav-top-full.json     # labelled items, by text (different DOM is fine)
node compare-geo.cjs ua-nav-top-full.json kit-nav-top-full.json      # every visible box: position, size, colour
```
`compare.cjs` stops with `EMPTY FILE` when an extraction has no sections, so an empty run cannot pass silently.

## Covered (all with 0 differences at 1440×900, light and dark)
- Buttons: 5 variants × 4 sizes, disabled, with icon.
- Inputs, Field, Textarea, Select, Switch, Checkbox, Segmented, Slider, Stepper with Row.
- Badges (5 tones), Dot, Card with header and body, PageHeader, Dialog.
- Hover state of all 43 interactive elements; keyboard focus state of the 28 that take focus.
- Navigation in all 7 modes: top, start and end side bars, bottom dock, mini top, mini side, auto-hide side.
  Labelled items match by text. Every visible box matches by position, size and colour, except one transparent
  layout wrapper around the window buttons in the top bar.

## Not covered yet
- Scan and print dialogs with the same data in both apps (the original reads the scanner and printer through Tauri).
- Full pages (dashboard, document, documents, more, settings, setup).
- Focus rings and pressed states of the navigation items; the dark theme for navigation.
- Pixel comparison of screenshots (this compares computed values, not pixels).
