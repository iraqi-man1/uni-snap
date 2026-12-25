/** Everything the pages ask of the app. In a plain browser (npm run dev) a small stand-in answers. */
import { isTauri, invoke } from "@blueprint/shared/native";
import type { Lang } from "@blueprint/themes/theme";
import type { Rect } from "./coords";

export interface CaptureStart { session: number; width: number; height: number }
export interface HotkeyState { keys: string; active: boolean }

export interface Native {
  /** Called for each new capture, including one that began before the page was ready. */
  onStart(cb: (s: CaptureStart) => void): void;
  onEnd(cb: (session: number) => void): void;
  /** Another monitor's page took over the selection. */
  onClaimed(cb: () => void): void;
  claim(): void;
  /** Another monitor's page holds annotations, so its selection must not be taken over. */
  onLocked(cb: (locked: boolean) => void): void;
  lock(locked: boolean): void;
  frame(session: number): Promise<ArrayBuffer>;
  ready(session: number): Promise<void>;
  cleared(session: number): Promise<void>;
  cancel(session: number): Promise<void>;
  /** Without `image` the app crops its own original. With it, those RGBA rows are used instead. */
  copy(session: number, rect: Rect, image: Uint8Array | null): Promise<void>;
  /** False when the user closed the save dialog. */
  save(session: number, rect: Rect, image: Uint8Array | null, name: string): Promise<boolean>;
  /** For the tray menu, which is not part of any page. */
  setLanguage(lang: Lang): Promise<void>;
  /** Whether Windows starts the app at sign-in. */
  autostart(): Promise<boolean>;
  setAutostart(on: boolean): Promise<boolean>;
  updateWaiting(waiting: boolean): Promise<void>;
  hotkey(): Promise<HotkeyState>;
  pauseHotkey(): Promise<void>;
  resumeHotkey(): Promise<HotkeyState>;
  /** Rejects with "taken" or "invalid"; the old hotkey then stays. */
  setHotkey(keys: string): Promise<HotkeyState>;
}

const CLAIM = "overlay:claim";
const LOCK = "overlay:lock";
const self = () => import("@tauri-apps/api/webviewWindow").then((m) => m.getCurrentWebviewWindow());

/** Sends the annotated image as bytes, ahead of the command that uses it. */
async function sendImage(session: number, rect: Rect, image: Uint8Array | null): Promise<boolean> {
  if (!image) return false;
  const { invoke: raw } = await import("@tauri-apps/api/core");
  await raw("overlay_image", image, { headers: { session: String(session), width: String(rect.w), height: String(rect.h) } });
  return true;
}

const tauri: Native = {
  onStart: async (cb) => {
    await (await self()).listen<CaptureStart>("capture:start", (e) => cb(e.payload));
    const current = await invoke<CaptureStart | null>("overlay_current");
    if (current) cb(current);
  },
  onEnd: async (cb) => void (await self()).listen<number>("capture:end", (e) => cb(e.payload)),
  onClaimed: async (cb) => {
    const w = await self();
    await w.listen<string>(CLAIM, (e) => e.payload !== w.label && cb());
  },
  claim: async () => {
    const w = await self();
    await w.emit(CLAIM, w.label);
  },
  onLocked: async (cb) => {
    const w = await self();
    await w.listen<{ from: string; locked: boolean }>(LOCK, (e) => e.payload.from !== w.label && cb(e.payload.locked));
  },
  lock: async (locked) => {
    const w = await self();
    await w.emit(LOCK, { from: w.label, locked });
  },
  frame: (session) => invoke("overlay_frame", { session }),
  ready: (session) => invoke("overlay_ready", { session }),
  cleared: (session) => invoke("overlay_cleared", { session }),
  cancel: (session) => invoke("capture_cancel", { session }),
  copy: async (session, rect, image) => invoke("capture_copy", { session, rect, annotated: await sendImage(session, rect, image) }),
  save: async (session, rect, image, name) =>
    invoke("capture_save", { session, rect, annotated: await sendImage(session, rect, image), name }),
  setLanguage: (lang) => invoke("language_set", { lang }),
  autostart: () => invoke("autostart_state"),
  setAutostart: (on) => invoke("autostart_set", { on }),
  updateWaiting: (waiting) => invoke("update_waiting", { waiting }),
  hotkey: () => invoke("hotkey_state"),
  pauseHotkey: () => invoke("hotkey_pause"),
  resumeHotkey: () => invoke("hotkey_resume"),
  setHotkey: (keys) => invoke("hotkey_set", { keys }),
};

export const native: Native = isTauri ? tauri : (await import("./native.dev")).dev;
