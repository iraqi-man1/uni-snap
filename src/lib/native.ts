/** Everything the pages ask of the app. In a plain browser (npm run dev) a small stand-in answers. */
import { isTauri, invoke } from "@blueprint/shared/native";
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
  frame(session: number): Promise<ArrayBuffer>;
  ready(session: number): Promise<void>;
  cleared(session: number): Promise<void>;
  cancel(session: number): Promise<void>;
  copy(session: number, rect: Rect): Promise<void>;
  /** False when the user closed the save dialog. */
  save(session: number, rect: Rect, name: string): Promise<boolean>;
  hotkey(): Promise<HotkeyState>;
  pauseHotkey(): Promise<void>;
  resumeHotkey(): Promise<HotkeyState>;
  /** Rejects with "taken" or "invalid"; the old hotkey then stays. */
  setHotkey(keys: string): Promise<HotkeyState>;
}

const CLAIM = "overlay:claim";
const self = () => import("@tauri-apps/api/webviewWindow").then((m) => m.getCurrentWebviewWindow());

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
  frame: (session) => invoke("overlay_frame", { session }),
  ready: (session) => invoke("overlay_ready", { session }),
  cleared: (session) => invoke("overlay_cleared", { session }),
  cancel: (session) => invoke("capture_cancel", { session }),
  copy: (session, rect) => invoke("capture_copy", { session, rect }),
  save: (session, rect, name) => invoke("capture_save", { session, rect, name }),
  hotkey: () => invoke("hotkey_state"),
  pauseHotkey: () => invoke("hotkey_pause"),
  resumeHotkey: () => invoke("hotkey_resume"),
  setHotkey: (keys) => invoke("hotkey_set", { keys }),
};

export const native: Native = isTauri ? tauri : (await import("./native.dev")).dev;
