# UI-COMPONENTS

Our own controls. Nothing here uses a native browser control, so the look is the same in every app.

## Import

```ts
import { Button, Dialog, Select, Segmented, Switch, Card, PageHeader } from "@blueprint/ui";
```

## Components

| Component | File | Notes |
|---|---|---|
| `Button` | `button.tsx` | Variants `primary`, `secondary` (default), `ghost`, `subtle`, `danger`. Sizes `sm`, `md` (default), `lg`, `icon`. `loading` shows a spinner. |
| `Input`, `Textarea`, `Field` | `input.tsx` | Logical padding, so `icon` and `end` follow the reading direction. |
| `Card`, `CardHeader`, `CardBody`, `PageHeader`, `Page` | `card.tsx` | Standard page frame with fade-in. |
| `Badge` | `badge.tsx` | Tones `neutral`, `accent`, `danger`, `warning`, `success`. |
| `Dialog` | `dialog.tsx` | Native `<dialog>` as a modal, with our look. `data-autofocus` marks the first control. |
| `Popover` | `popover.tsx` | Anchored floating panel; flips above when short of room. |
| `Select` | `select.tsx` | Custom listbox with type-ahead, keyboard and optional search. |
| `Checkbox`, `Radio`, `Switch`, `Segmented`, `Slider` | `toggles.tsx` | Form controls. |
| `EmptyState` | `empty.tsx` | Title, sentence, action, line-art. |
| `Skeleton`, `SkeletonRows` | `skeleton.tsx` | Loading placeholders. |

## Visual specification

Radius `rounded-md` (6 px). Text 13.5 px, weight 500. Icons 16 px. Pressing shrinks the control to 97 % in 120 ms.
Disabled: 45 % opacity, no pointer events. Focus: a 2 px ring in `--ring`.

### Button colours (light / dark)

| Variant | Background | Text | Border | Hover |
|---|---|---|---|---|
| primary | `--accent` | `--accent-fg` | none | `--accent-hover` |
| secondary | `--surface` | `--fg` | `--border-strong` at 80 % | `--surface-2` |
| ghost | transparent | `--fg` | none | `--surface-2` |
| subtle | `--accent-soft` | `--accent-strong` | none | `--accent-soft` at 70 % |
| danger | `--surface` | `--danger` | `--danger` at 30 % | `--danger-soft` |

Primary and subtle follow the chosen accent. Other colours are fixed by the tokens.
Accent values are listed in THEMES/theme.ts.

## Rules for AI agents

1. Use these components. Do not add a new button, dialog or select in an app.
2. If something is missing, add it here (a generic component), not in the app.
3. Never use `window.alert`, `window.confirm` or native `<select>`. Use `toast`, `confirmDialog` and `Select`.
