# AI-INSTRUCTIONS: how to build an app from this Blueprint

Read this file first. Then read `ARCHITECTURE.md` (structure) and `DESIGN-SPEC.md` (look). Use `COMPONENT-INVENTORY.md` to find the kit file for any UI element.

## Input you will receive

1. This Blueprint folder.
2. A feature list for the new app: its pages, data, actions and rules, in plain words. No visual description is needed: the look comes from the Blueprint.

## Hard rules (never break these)

1. **Use the kit for every UI element.** Buttons from `@blueprint/ui/button`, inputs from `@blueprint/ui/input`, dialogs from `@blueprint/ui/dialog`, and so on. Do not write new buttons, inputs, dialogs, tables or menus.
2. **Fonts:** only IBM Plex Sans Arabic (body) and Noto Kufi Arabic (headings, class `font-display`). Do not add other fonts.
3. **Colours:** only the tokens (`bg-surface`, `text-muted`, `bg-accent`, `border-border`, and so on). No hex colours in components. The accent comes from the user's setting, never from code.
4. **Every user-visible string goes through `useT()` / `t()`**, with an Arabic and an English key in the app's dictionaries (`src/messages.ts`). Never hard-code text in JSX.
5. **App identity lives only in `src/app.config.ts`** (`configureKit`). Do not hard-code the app name, storage keys or the repository.
6. **Storage keys** use the app's `storagePrefix`. Never write `localStorage` directly; use `usePrefs`.
7. **Dependency direction** must not be reversed (see `ARCHITECTURE.md`). A kit file never imports from the app.
8. **Platform code stays behind an interface.** Scanners, printers, OCR, file dialogs and the document store are passed in as engines or props. Do not put them in the kit.
9. **Navigation** is `NavShell` with a list of `NavGroup`s. Never build a custom sidebar or top bar.
10. **Right-to-left first.** The default language is Arabic (`dir="rtl"`). Use logical CSS (`ps-`, `pe-`, `ms-`, `me-`, `start-`, `end-`) and do not use `left-`/`right-` for layout, except the window buttons, which are deliberately physical.

## Build steps

1. **Create the app folder** from `APP-TEMPLATE/` (copy it, then vendor the kit into `kit/` by copying the Blueprint folders: `DESIGN-SYSTEM`, `UI-COMPONENTS`, `NAVIGATION`, `MOTION`, `THEMES`, `SETTINGS`, `SHARED-SYSTEMS`, `GITHUB-UPDATER`, into `kit/`).
2. **Set the identity** in `src/app.config.ts`: name (ar and en), `storagePrefix` (unique), `repo` (or `null`), `exportFolder`. Set `productName` and `identifier` in `src-tauri/tauri.conf.json`.
3. **Write the feature map.** From the feature list, make one page per feature area. For each page, list the kit components it uses. Put the list in `DOCUMENTATION/PAGES.md` before you write code.
4. **Write the data layer** in `src/lib/` (types, store, persistence). Keep it independent of React.
5. **Write the pages** in `src/pages/`, using `Page`, `PageHeader`, `Card`, `DataTable`, `SettingsPanel`, `ScanDialog`, `PrintDialog` and the other kit parts.
6. **Register the navigation** in `src/App.tsx`: one `NavGroup` list, one `NavShell`, one `CommandPalette` with the app's commands, one `ShortcutsPanel` with the app's shortcuts.
7. **Add platform engines** for anything that touches the machine (scanner, printer, OCR, file save). Implement the interfaces in `UI-COMPONENTS/scan/types.ts` and `UI-COMPONENTS/print/types.ts`. For the desktop, copy `APP-TEMPLATE/src-tauri/src/updates.rs` and add the commands.
8. **Write the strings** in `src/messages.ts` (Arabic and English).
9. **Check:** `npm run typecheck`, `npm test`, `npm run build`. Then run the app and check each page in light and dark mode, in both languages.
10. **Report** what was built, what was left out, and any feature that could not be matched to a kit component.

## When a feature needs something the kit does not have

1. Look in `COMPONENT-INVENTORY.md` for a similar element.
2. Compose it from kit parts (for example, a stat card is `Card` + `CardBody` + a number).
3. If it is truly new and generic, add it to `UI-COMPONENTS/` in the Blueprint (not only in the app), with its strings, and record it in `COMPONENT-INVENTORY.md`.
4. Never copy a component from another app into this one without moving it into the kit first.

## Checklist before you finish

- [ ] No hex colours, no new fonts, no hard-coded text.
- [ ] Every button is `Button` with a variant (`primary` for the main action, `secondary` default, `ghost` for toolbars, `subtle` for highlights, `danger` for destructive).
- [ ] Every dialog closes with Escape and has a footer with cancel and the main action.
- [ ] Every list has an empty state (`EmptyState`) and a loading state (`Skeleton`).
- [ ] Every destructive action asks first (`confirmDialog`) and offers undo where possible (`toast` with an action).
- [ ] Keyboard: Ctrl K, ?, Alt arrows, and the page's own shortcuts are listed in `ShortcutsPanel`.
- [ ] Arabic and English both work, and the layout holds in RTL and LTR.
- [ ] `npm run typecheck`, `npm test` and `npm run build` pass.
