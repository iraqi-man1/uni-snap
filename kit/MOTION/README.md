# MOTION

Every animation is a named class or keyframe in `motion.css`. Use the class; do not invent a new one for a single screen.

| Class | What it does | Where |
|---|---|---|
| `.u-page` | Page fades in | Every page (`Page` in UI-COMPONENTS does this) |
| `.u-stagger` | Children rise one after another | Lists and card grids |
| `.u-press` | Background and colour transition, and a 97 % press | Every button and clickable tile |
| `.u-pop`, `.u-pop-in` | Spring pop, and quick drop-in | Check marks, popovers |
| `.u-menu` | Context menu opens | Context menu |
| `.u-toast-in`, `.u-toast-out` | Toast slides in and out | Toaster |
| `.u-skel` | Loading placeholder with a sheen | Skeleton |
| `.u-spin` | Spinner | Button `loading` |
| `.u-shimmer` | Gold runner along an edge | Progress bars |
| `.u-float`, `.u-draw`, `.u-ring`, `.u-burst` | Decorative line-art and success moments | EmptyState, celebration |
| `.u-jiggle` | Items wobble in arrange mode | Navigation (when arranging) |

## Rules

- Respect reduced motion. CSS does this already (`data-motion="reduce"` and the OS setting). JavaScript animations must check `reduceMotion()`.
- Theme changes use the crossfade in `THEMES/theme.ts`, not transitions on each element.
- Moving the navigation uses `withViewTransition()`, so the bar slides to its new edge.
- Durations: 120 ms press, 150 ms colour, 200 to 320 ms structural. Longer needs a reason.

## Dock magnification

The dock (`NAVIGATION/Nav.tsx`) scales tiles under the pointer with a cosine falloff and a spring toward the target size. Tuning constants are at the top of that file: `TILE` 44 px, `RADIUS` 140 px, `MAX_SCALE` 1.36.
