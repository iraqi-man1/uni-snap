# BRANDING

Logo and splash rules, shared by every app.

## Rules

- **The logo is not inside the app.** No logo in the top bar, side bar, dock or title bar. The logo appears only on the splash screen when the app starts.
- **Splash:** `splash.html` is the template for the app's `index.html`. Replace `{{APP_NAME}}` with the product name, and replace the inline mark SVG with `app-mark.svg` (or your own mark). The splash fades out after the first screen is ready, and never sooner than 1.5 s (`SHARED-SYSTEMS/lifecycle.ts`).
- **Window buttons** (desktop only) sit at the physical top-right corner in every language, in this order from left to right: minimise, maximise, close.
- `app-mark.svg` is also used as the favicon and in `render-icons.mjs` output.

## Files

| File | Use |
|---|---|
| `splash.html` | Template for `index.html` (splash markup, its CSS and animations). |
| `app-mark.svg` | The mark for this kit's demo app. Replace it for each app. |
| `brand.json` | Input for `GITHUB-UPDATER/scripts/render-icons.mjs`. |
