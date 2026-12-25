# DESIGN-SYSTEM

Colour tokens, typography and base styles. Everything is a CSS variable, so one stylesheet serves light, dark and any accent.

| File | Contents |
|---|---|
| `tokens.css` | Neutral and semantic colours, light and dark, nav tones, backdrops, density, base element styles, scrollbars, `kbd`, print. |
| `fonts.css` | IBM Plex Sans Arabic (text) and Noto Kufi Arabic (headings), bundled offline. |
| `kit.css` | The single entry point an app imports. Pulls in fonts, tokens, motion and component CSS, and tells Tailwind to scan the kit. |
| `index.ts` | Radii, sizes and font names as constants, for JavaScript code that needs them. |

## Token names

| Token | Use |
|---|---|
| `--bg`, `--canvas` | Window background, behind cards. |
| `--surface`, `--surface-2` | Cards and inputs, and hover / inset surfaces. |
| `--border`, `--border-strong` | Hairlines, and control outlines. |
| `--fg`, `--muted` | Text, and secondary text. |
| `--accent`, `--accent-hover`, `--accent-strong`, `--accent-soft`, `--accent-fg`, `--accent-on-dark`, `--ring` | Accent family. Set per accent by `THEMES/theme.ts`. |
| `--danger`, `--warning`, `--success` (+ `-soft`) | Semantic colours. |
| `--sidebar`, `--sidebar-2`, `--sidebar-fg`, `--sidebar-muted`, `--sidebar-strong` | Navigation bar colours (follow `navTone`). |

In Tailwind, use `bg-accent`, `text-muted`, `border-border`, `bg-surface-2` and so on (the `@theme inline` block maps them).

Never hard-code a hex colour in a component. If a colour is missing, add a token here first.
