# Release scripts

| Script | Command | What it does |
|---|---|---|
| `bump-version.mjs` | `npm run bump 1.2.0` | Writes the version to `package.json`, `tauri.conf.json`, `Cargo.toml` and `Cargo.lock` (the app's own crate entry). Reminds you to add the CHANGELOG section. |
| `release-notes.mjs` | `node scripts/release-notes.mjs 1.2.0 <sha>` | Builds the release body: CHANGELOG section, then `<!-- install -->`, then the download section. Used by the CI workflow. |
| `render-icons.mjs` | `node scripts/render-icons.mjs` | Renders the icon and social preview from `BRANDING/brand.json` and the app mark. Needs the pre-installed Chromium through Playwright. |

Add to `package.json`: `"bump": "node scripts/bump-version.mjs"`.
