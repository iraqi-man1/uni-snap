# Release workflow

`release.yml` is a template. Before using it:

1. Replace every `APP_NAME_PLACEHOLDER` with the product name (the same value as `APP_NAME` in `updates.rs` and `productName` in `tauri.conf.json`).
2. Copy the file to `.github/workflows/release.yml` and copy `release-install.md` to `.github/release-install.md`.
3. The app's `package.json` needs `typecheck` and `test` scripts; the workflow runs both.
4. The release is published only from the default branch, once per version (the job skips when the tag exists).

Installer files: `<APP_NAME>_<version>_x64-setup.exe` (NSIS, Arabic and English builds) and the MSI. Missing files break the updater's name check, so keep the names.
