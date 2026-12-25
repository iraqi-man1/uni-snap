import "./app.config";
import { createRoot } from "react-dom/client";
import "./index.css";
import { applyCurrent, usePrefs } from "@blueprint/settings/prefs";
import { kit } from "@blueprint/shared/config";
import { keepChecking, reportUpdates } from "./lib/updates";
import { Overlay } from "./overlay/Overlay";
import { SettingsWindow } from "./settings/SettingsWindow";

const query = new URLSearchParams(location.search);
const overlay = query.get("view") === "overlay";
document.documentElement.dataset.view = overlay ? "overlay" : "settings";

// Page zoom would break the match between CSS pixels and screen pixels, so the overlay ignores it.
if (overlay) usePrefs.setState({ zoom: 100 });
applyCurrent(false);

// Every window has its own page. A setting changed in one shows in the others at once.
window.addEventListener("storage", (e) => {
  const name = e.key?.startsWith(kit.storagePrefix) ? e.key.slice(kit.storagePrefix.length) : "";
  if (!["theme", "lang", "autoUpdate", "custom"].includes(name) || e.newValue === null) return;
  usePrefs.setState({ [name]: JSON.parse(e.newValue) });
  applyCurrent(false);
});

if (!overlay || query.has("main")) reportUpdates();
if (query.has("main")) keepChecking();

createRoot(document.getElementById("root")!).render(overlay ? <Overlay /> : <SettingsWindow />);
