/** Stand-in for the desktop app in a plain browser: a test image, and calls recorded on window.snap. */
import { useEditor } from "../annotate/editor";
import type { CaptureStart, HotkeyState, Native } from "./native";

type Call = { name: string; [k: string]: unknown };
const calls: Call[] = [];
const on = { start: (_: CaptureStart) => {}, end: (_: number) => {}, claimed: () => {}, locked: (_: boolean) => {} };
let session = 0;
let autostart = true;
let hotkey: HotkeyState = { keys: "Ctrl+Alt+KeyS", active: true };
const size = () => ({ width: Math.round(innerWidth * devicePixelRatio), height: Math.round(innerHeight * devicePixelRatio) });
const start = () => on.start({ session: ++session, ...size() });
const end = () => on.end(session);

Object.assign(window, { snap: { calls, editor: useEditor, start, claimed: () => on.claimed(), locked: (v: boolean) => on.locked(v) } });

export const dev: Native = {
  onStart: (cb) => { on.start = cb; start(); },
  onEnd: (cb) => { on.end = cb; },
  onClaimed: (cb) => { on.claimed = cb; },
  claim: () => { calls.push({ name: "claim" }); },
  onLocked: (cb) => { on.locked = cb; },
  lock: (locked) => { calls.push({ name: "lock", locked }); },
  frame: async () => {
    const { width, height } = size();
    const px = new Uint8ClampedArray(width * height * 4);
    for (let y = 0, i = 0; y < height; y++)
      for (let x = 0; x < width; x++, i += 4) {
        px[i] = x & 255;
        px[i + 1] = y & 255;
        px[i + 2] = ((x >> 8) << 4) | (y >> 8);
        px[i + 3] = 255;
      }
    return px.buffer;
  },
  ready: async (s) => { calls.push({ name: "ready", session: s }); },
  cleared: async (s) => { calls.push({ name: "cleared", session: s }); },
  cancel: async () => { calls.push({ name: "cancel" }); end(); },
  copy: async (_, rect, image) => { calls.push({ name: "copy", rect, image }); end(); },
  save: async (_, rect, image, file) => { calls.push({ name: "save", rect, image, file }); return false; },
  setLanguage: async (lang) => { calls.push({ name: "language", lang }); },
  autostart: async () => autostart,
  setAutostart: async (on) => (autostart = on),
  updateWaiting: async (waiting) => { calls.push({ name: "update", waiting }); },
  hotkey: async () => hotkey,
  pauseHotkey: async () => {},
  resumeHotkey: async () => hotkey,
  setHotkey: async (keys) => {
    if (keys === "Ctrl+Alt+KeyT") throw "taken"; // to try the error message
    hotkey = { keys, active: true };
    return hotkey;
  },
};
