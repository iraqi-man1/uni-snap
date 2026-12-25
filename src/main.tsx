import "./app.config";
import { createRoot } from "react-dom/client";
import "./index.css";
import { applyCurrent, usePrefs } from "@blueprint/settings/prefs";
import { Overlay } from "./overlay/Overlay";
import { ShortcutWindow } from "./shortcut/ShortcutWindow";

const view = new URLSearchParams(location.search).get("view") === "overlay" ? "overlay" : "settings";
document.documentElement.dataset.view = view;

// Page zoom would break the match between CSS pixels and screen pixels, so the overlay ignores it.
if (view === "overlay") usePrefs.setState({ zoom: 100 });
applyCurrent(false);

createRoot(document.getElementById("root")!).render(view === "overlay" ? <Overlay /> : <ShortcutWindow />);
