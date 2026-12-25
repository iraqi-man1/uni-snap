import { existsSync } from "node:fs";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";
import tailwindcss from "@tailwindcss/vite";
import pkg from "./package.json" with { type: "json" };

/** Finds the kit: the folder with SHARED-SYSTEMS, walking up from here, or ./kit/ inside the app. */
function findKitDir(start: string): string {
  let dir = start;
  for (;;) {
    if (existsSync(resolve(dir, "SHARED-SYSTEMS"))) return dir;
    if (existsSync(resolve(dir, "kit/SHARED-SYSTEMS"))) return resolve(dir, "kit");
    const up = dirname(dir);
    if (up === dir) throw new Error("Blueprint kit not found: copy it to ./kit or set the folder above the app");
    dir = up;
  }
}

const here = dirname(fileURLToPath(import.meta.url));
const kit = findKitDir(here);
const k = (folder: string) => resolve(kit, folder);

// Each kit category has its own alias. Keep this list in sync with tsconfig.json "paths".
const aliases = {
  "@blueprint/design": k("DESIGN-SYSTEM"),
  "@blueprint/ui": k("UI-COMPONENTS"),
  "@blueprint/nav": k("NAVIGATION"),
  "@blueprint/motion": k("MOTION"),
  "@blueprint/themes": k("THEMES"),
  "@blueprint/settings": k("SETTINGS"),
  "@blueprint/shared": k("SHARED-SYSTEMS"),
  "@blueprint/updater": k("GITHUB-UPDATER"),
};

// One copy of each library, even when a kit file lives outside the app folder.
const dedupe = ["react", "react-dom", "zustand", "lucide-react", "class-variance-authority", "clsx", "tailwind-merge"];

// Tauri expects a fixed port and no clearing of the terminal.
export default defineConfig({
  plugins: [react(), tailwindcss()],
  resolve: { alias: aliases, dedupe },
  define: { __APP_VERSION__: JSON.stringify(pkg.version) },
  clearScreen: false,
  server: { port: 1440, strictPort: true, fs: { allow: [here, kit] } },
  envPrefix: ["VITE_", "TAURI_"],
  build: { target: "es2022", chunkSizeWarningLimit: 1500 },
  test: { environment: "happy-dom" },
} as never);
