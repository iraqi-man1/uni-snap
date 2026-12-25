// The ONLY place the app states its identity. Import this file first in main.tsx.
import { configureKit } from "@blueprint/shared/config";
import pkg from "../package.json" with { type: "json" };
import "./messages";

configureKit({
  appName: { ar: "Uni Snap", en: "Uni Snap" },
  appVersion: pkg.version,
  storagePrefix: "unisnap.",
  repo: "iraqi-man1/uni-snap", // the updater reads its releases; works only once the repository is public
  exportFolder: "UniSnap",
  autoUpdateCheck: false, // no network use until the user asks for it
});
