# SETTINGS

Stored preferences and the Settings page.

| File | Job |
|---|---|
| `prefs.ts` | The `usePrefs` store. Visual settings (theme, accent, nav tone, backdrop, density, zoom, motion, language), navigation (`nav`: position, size, width, order, hidden), `autoUpdate`, and `custom` values for the app. Each value is saved as `storagePrefix + key` and applied to `<html>` at once. |
| `SettingsPanel.tsx` | The Settings page: appearance, bar position and size, page order and hiding, text size, motion, language, auto-update, shortcuts, and the Updates panel. |

## Rules

- Never write `localStorage` directly. Use `usePrefs.getState().set(key, value)`.
- App-specific values go through `getCustom(key, fallback)` and `setCustom(key, value)`.
- `SettingsPanel` takes the app's `pages` (its nav groups, unfiltered). It does not decide what the pages are.
- Moving the bar goes through `moveNavigation` (in `NAVIGATION/shell.tsx`), which runs a View Transition.

## Usage

```tsx
<SettingsPanel pages={navGroups} onResetNav={() => usePrefs.getState().setNav({ order: [], hidden: [] })} shortcutKey="?" />
```
