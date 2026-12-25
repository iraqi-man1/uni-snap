## Download and install

| File | Use it when |
|---|---|
| `{{N}}` NSIS `_x64-setup.exe` (Arabic and English) | Most users. Installs, and the in-app updater uses this file. |
| MSI | Managed or enterprise installs. |

**Steps:** download the setup file, run it, and follow the wizard.

**Verify (optional):** compare the file's SHA-256 with `SHA256SUMS.txt` in this release.

```
Get-FileHash <file>.exe -Algorithm SHA256
```

Commit `{{SHA}}` · Release `{{V}}`
