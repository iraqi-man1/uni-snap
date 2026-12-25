/**
 * Bridge to the Tauri shell. Each function also works in a plain browser (npm run dev), where
 * desktop-only features fall back to browser equivalents.
 */
import { t, registerMessages } from "./i18n";
import { toast } from "./services";

registerMessages("ar", { "export.saved": "تم الحفظ", "export.savedTo": "تم الحفظ في {path}", "export.openFolder": "فتح المجلد" });
registerMessages("en", { "export.saved": "Saved", "export.savedTo": "Saved to {path}", "export.openFolder": "Open folder" });

export const isTauri = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

export async function invoke<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  const core = await import("@tauri-apps/api/core");
  return core.invoke<T>(cmd, args);
}

async function win() {
  const m = await import("@tauri-apps/api/window");
  return m.getCurrentWindow();
}

/** Window controls for a custom (frameless) title bar. No-ops in the browser. */
export const windowCtl = {
  minimize: async () => isTauri && (await win()).minimize(),
  toggleMaximize: async () => isTauri && (await win()).toggleMaximize(),
  close: async () => isTauri && (await win()).close(),
  isMaximized: async () => (isTauri ? (await win()).isMaximized() : false),
  onResized: async (cb: () => void) => {
    if (!isTauri) return () => {};
    return (await win()).onResized(cb);
  },
  setFullscreen: async (v: boolean) => {
    if (isTauri) await (await win()).setFullscreen(v);
    else if (v) document.documentElement.requestFullscreen?.().catch(() => {});
    else if (document.fullscreenElement) document.exitFullscreen?.().catch(() => {});
  },
};

/** Open a link in the system browser (desktop) or a new tab (browser). Only https links are accepted. */
export async function openUrl(url: string) {
  if (!/^https:\/\//.test(url)) throw new Error("openUrl: only https links");
  if (isTauri) {
    const m = await import("@tauri-apps/plugin-opener");
    await m.openUrl(url);
  } else window.open(url, "_blank", "noopener");
}

/**
 * Save bytes to Documents/<exportFolder>/<name> (desktop; the Rust side names the file) or start a
 * browser download. The Rust command is `save_export`, see APP-TEMPLATE/src-tauri.
 */
export async function saveExport(name: string, data: Blob) {
  if (isTauri) {
    const bytes = new Uint8Array(await data.arrayBuffer());
    const path = await invoke<string>("save_export", { name, data: Array.from(bytes) });
    toast.success(t("export.savedTo", { path }), {
      label: t("export.openFolder"),
      run: async () => {
        const m = await import("@tauri-apps/plugin-opener");
        await m.revealItemInDir(path);
      },
    });
    return path;
  }
  const url = URL.createObjectURL(data);
  const a = document.createElement("a");
  a.href = url;
  a.download = name;
  a.click();
  setTimeout(() => URL.revokeObjectURL(url), 2000);
  toast.success(t("export.saved"));
  return name;
}

/** Open the OS file picker through a hidden input (must be called from a click handler). */
export function pickFiles(accept = "", multiple = true): Promise<File[]> {
  return new Promise((resolve) => {
    const i = document.createElement("input");
    let done = false;
    const finish = (files: File[]) => {
      if (done) return;
      done = true;
      resolve(files);
      i.remove();
    };
    i.type = "file";
    i.accept = accept;
    i.multiple = multiple;
    i.style.display = "none";
    i.onchange = () => finish(Array.from(i.files ?? []));
    // Some hosts send "cancel" just before "change"; wait a moment before giving up.
    i.oncancel = () => setTimeout(() => finish([]), 400);
    document.body.appendChild(i);
    i.click();
  });
}
