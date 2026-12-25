// The ONLY place the app states its identity. Import this file first in main.tsx.
import { configureKit } from "@blueprint/shared/config";
import pkg from "../package.json" with { type: "json" };
import "./messages";

configureKit({
  appName: { ar: "Uni Snap", en: "Uni Snap" },
  appVersion: pkg.version,
  storagePrefix: "unisnap.",
  repo: null, // no network use; the updater is decided in phase 4
  exportFolder: "UniSnap",
  autoUpdateCheck: false,
});
