# GITHUB-UPDATER

In-app updates from GitHub Releases, with SHA-256 verification. It works for any app that publishes a Windows installer and a `SHA256SUMS.txt`.

## Parts

| Part | File | Job |
|---|---|---|
| Store | `updater.ts` | Checks, caches, downloads, verifies, installs. Error codes are translated in the panel. |
| Panel | `UpdatesPanel.tsx` | The Updates page: versions, check, progress, retry, release notes. |
| Versions | `version.ts` | `cmpVersion`, and `notesOf` (release text above the `<!-- install -->` marker). |
| Rust core | `rust/core/` | Pure logic (no Tauri): parse the Atom feed, read checksums, validate names, read changelog sections. Tested on Linux with `cargo test`. |
| Rust glue | `rust/tauri/updates.rs` | Tauri commands: `check_updates`, `download_update`, `install_update`, `updates_folder`. |
| Scripts | `scripts/` | `bump-version.mjs` (one command changes every version), `release-notes.mjs` (builds the release body). |
| CI | `workflow/release.yml` | Tests, builds NSIS (ar + en) and MSI, publishes the release with SHA256SUMS. |

## Flow

1. Check: GitHub API (`/releases`, `/releases/latest`), falling back to `releases.atom` if the API is rate-limited.
2. Download to the app's data folder, streaming progress events.
3. Compare the SHA-256 with `SHA256SUMS.txt`. Mismatch deletes the file.
4. Install: ShellExecute with `/P /UPDATE /R` (passive, keeps shortcuts, relaunches). Six retries cover antivirus locks. The app then exits so the installer can replace files.

## Set up for a new app

1. `configureKit({ repo: "owner/name", appVersion: pkg.version, appName: {...}, storagePrefix: "myapp." })`.
2. Copy `rust/tauri/updates.rs` into `src-tauri/src/`, and set `APP_NAME` at its top to the product name (it must match `productName` in `tauri.conf.json`, since the installer name is `<APP_NAME>_<version>_x64-setup.exe`).
3. Register the commands in `lib.rs` (`updates::check_updates`, `updates::download_update`, `updates::install_update`, `updates::updates_folder`).
4. Allow `https://api.github.com` in the CSP `connect-src` and `https://github.com` for the opener.
5. Copy `workflow/release.yml` to `.github/workflows/` and replace `APP_NAME_PLACEHOLDER`.

The repository must be public, or unauthenticated requests get 404.
