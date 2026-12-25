// Release body: the CHANGELOG section for the version, then the <!-- install --> marker (the in-app
// updater shows only what comes before it), then the download section from .github/release-install.md.
// Usage: node scripts/release-notes.mjs <version> [commit-sha]
import { readFileSync } from "node:fs";

const v = process.argv[2];
const sha = process.argv[3] || "main";
const md = readFileSync(new URL("../CHANGELOG.md", import.meta.url), "utf8");
const lines = [];
let take = false;
for (const line of md.split(/\r?\n/)) {
  if (line.startsWith("## ")) {
    if (take) break;
    take = line.slice(3).trim().replace(/^\[?v?/, "").startsWith(v);
    continue;
  }
  if (take) lines.push(line);
}
const notes = lines.join("\n").trim() || "Improvements and fixes.";
const install = readFileSync(new URL("../.github/release-install.md", import.meta.url), "utf8")
  .replaceAll("{{V}}", `v${v}`)
  .replaceAll("{{N}}", v)
  .replaceAll("{{SHA}}", sha)
  .trim();
console.log(`${notes}

<!-- install -->

---

${install}`);
