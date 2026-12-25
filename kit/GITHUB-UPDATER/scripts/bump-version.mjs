// Usage: npm run bump 1.2.0
// Writes the version to package.json, src-tauri/tauri.conf.json, src-tauri/Cargo.toml and Cargo.lock
// (the crate's own entry only). Then add a "## v1.2.0" section to CHANGELOG.md.
import { readFileSync, writeFileSync } from "node:fs";

const v = process.argv[2];
if (!/^\d+\.\d+\.\d+$/.test(v ?? "")) {
  console.error("usage: npm run bump X.Y.Z");
  process.exit(1);
}
const cargoToml = readFileSync("src-tauri/Cargo.toml", "utf8");
const crate = cargoToml.match(/^\[package\][\s\S]*?^name = "([^"]+)"/m)?.[1];
if (!crate) {
  console.error("could not read the crate name from src-tauri/Cargo.toml");
  process.exit(1);
}
const edit = (path, fn) => writeFileSync(path, fn(readFileSync(path, "utf8")));
edit("package.json", (s) => s.replace(/"version": "[^"]+"/, `"version": "${v}"`));
edit("src-tauri/tauri.conf.json", (s) => s.replace(/"version": "[^"]+"/, `"version": "${v}"`));
edit("src-tauri/Cargo.toml", (s) => s.replace(/^version = "[^"]+"/m, `version = "${v}"`));
edit("src-tauri/Cargo.lock", (s) => s.replace(new RegExp(`(name = "${crate}"\\nversion = ")[^"]+"`), `$1${v}"`));
if (!readFileSync("CHANGELOG.md", "utf8").includes(`## v${v}`)) console.warn(`Remember to add "## v${v}" to CHANGELOG.md`);
console.log(`Version set to ${v}`);
