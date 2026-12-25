import { describe, expect, it } from "vitest";
import { cssToPixel, rectToCss, type Rect } from "./coords";
import { defaultFileName } from "./filename";
import { hotkeyFrom, hotkeyLabels } from "./hotkey";
import { blockedWhileTyping, captureAction } from "./keys";
import { MARGIN, placeLabel, placeToolbar } from "./placement";
import { fromDrag, HANDLES, isClick, moveRect, resizeRect } from "./selection";

const SCALES = [1, 1.25, 1.5, 1.75, 2];
const key = (o: Partial<KeyboardEvent>) =>
  ({ key: "", code: "", ctrlKey: false, altKey: false, shiftKey: false, metaKey: false, repeat: false, isComposing: false, ...o }) as KeyboardEvent;

describe("coordinates", () => {
  it("finds every physical pixel again at each scale", () => {
    for (const dpr of SCALES) {
      const bounds = { w: 3840, h: 2160 };
      for (let px = 0; px < bounds.w; px++) {
        // A mouse reports whole physical pixels, which arrive here divided by the scale.
        expect(cssToPixel({ x: px / dpr, y: 0 }, dpr, bounds).x).toBe(px);
        // Chromium stores positions as 32-bit floats in places.
        expect(cssToPixel({ x: Math.fround(px / dpr), y: 0 }, dpr, bounds).x).toBe(px);
      }
    }
  });
  it("stays inside the monitor", () => {
    expect(cssToPixel({ x: -5, y: 9999 }, 1.5, { w: 100, h: 50 })).toEqual({ x: 0, y: 49 });
  });
  it("draws a rectangle back on the same pixels", () => {
    const r = rectToCss({ x: 101, y: 33, w: 257, h: 11 }, 1.25);
    expect([r.x * 1.25, r.y * 1.25, r.w * 1.25, r.h * 1.25]).toEqual([101, 33, 257, 11].map((v) => expect.closeTo(v, 9)));
  });
});

describe("selection", () => {
  const bounds = { w: 1000, h: 800 };
  const r: Rect = { x: 100, y: 200, w: 300, h: 150 };

  it("includes both end pixels, in any drag direction", () => {
    expect(fromDrag({ x: 0, y: 0 }, { x: 999, y: 799 })).toEqual({ x: 0, y: 0, ...bounds });
    expect(fromDrag({ x: 9, y: 9 }, { x: 5, y: 7 })).toEqual({ x: 5, y: 7, w: 5, h: 3 });
  });
  it("tells a click from a drag", () => {
    expect(isClick({ x: 5, y: 5 }, { x: 7, y: 6 })).toBe(true);
    expect(isClick({ x: 5, y: 5 }, { x: 5, y: 8 })).toBe(false);
  });
  it("moves with a fixed size and stops at the edges", () => {
    expect(moveRect(r, { x: 0, y: 0 }, { x: 7, y: -9 }, bounds)).toEqual({ ...r, x: 107, y: 191 });
    expect(moveRect(r, { x: 0, y: 0 }, { x: 5000, y: -5000 }, bounds)).toEqual({ ...r, x: 700, y: 0 });
  });
  it("resizes only the dragged edges", () => {
    expect(resizeRect(r, "e", { x: 402, y: 0 }, { x: 412, y: 90 }, bounds)).toEqual({ ...r, w: 310 });
    expect(resizeRect(r, "nw", { x: 100, y: 200 }, { x: 90, y: 220 }, bounds)).toEqual({ x: 90, y: 220, w: 310, h: 130 });
  });
  it("reaches the screen edge even when the handle was grabbed off-centre", () => {
    expect(resizeRect(r, "se", { x: 394, y: 344 }, { x: 999, y: 799 }, bounds)).toEqual({ x: 100, y: 200, w: 900, h: 600 });
    expect(resizeRect(r, "nw", { x: 106, y: 206 }, { x: 0, y: 0 }, bounds)).toEqual({ x: 0, y: 0, w: 400, h: 350 });
  });
  it("flips past the opposite edge", () => {
    expect(resizeRect(r, "w", { x: 100, y: 0 }, { x: 450, y: 0 }, bounds)).toEqual({ ...r, x: 400, w: 50 });
  });
  it("is always a non-empty rectangle inside the monitor", () => {
    for (const start of [r, { x: 0, y: 0, w: 1, h: 1 }, { x: 999, y: 799, w: 1, h: 1 }, { x: 0, y: 0, ...bounds }])
      for (const h of HANDLES)
        for (let x = 0; x < 1000; x += 37)
          for (let y = 0; y < 800; y += 47) {
            const got = resizeRect(start, h, { x: 100, y: 200 }, { x, y }, bounds);
            const ok = got.x >= 0 && got.y >= 0 && got.w >= 1 && got.h >= 1 && got.x + got.w <= 1000 && got.y + got.h <= 800;
            if (!ok) throw new Error(`${h} ${x},${y} ${JSON.stringify(got)}`);
          }
  });
});

describe("placement", () => {
  it("keeps the toolbar and label on screen, apart from each other", () => {
    const screen = { w: 1280, h: 720 };
    const bar = { w: 830, h: 46 };
    const label = { w: 90, h: 24 };
    const inside = (p: { x: number; y: number }, s: typeof bar) =>
      p.x >= MARGIN && p.y >= MARGIN && p.x + s.w <= screen.w - MARGIN && p.y + s.h <= screen.h - MARGIN;
    for (const rtl of [true, false])
      for (let x = 0; x <= 1270; x += 127)
        for (let y = 0; y <= 710; y += 71)
          for (const w of [4, 60, 400, 1280])
            for (const h of [4, 60, 400, 720]) {
              const sel = { x, y, w: Math.min(w, 1280 - x), h: Math.min(h, 720 - y) };
              const b = placeToolbar(sel, bar, screen, rtl);
              const l = placeLabel(sel, label, screen, rtl, { ...b, ...bar });
              const apart = l.x + label.w <= b.x || b.x + bar.w <= l.x || l.y + label.h <= b.y || b.y + bar.h <= l.y;
              if (!inside(b, bar) || !inside(l, label) || !apart) throw new Error(JSON.stringify({ rtl, sel, b, l }));
            }
  });
});

describe("keys", () => {
  it("maps the capture shortcuts, also on an Arabic layout", () => {
    expect(captureAction(key({ key: "Escape" }))).toBe("cancel");
    expect(captureAction(key({ key: "Enter" }))).toBe("copy");
    expect(captureAction(key({ key: "s", code: "KeyS", ctrlKey: true }))).toBe("save");
    expect(captureAction(key({ key: "س", code: "KeyS", ctrlKey: true }))).toBe("save");
    expect(captureAction(key({ key: "o", code: "KeyS", ctrlKey: true }))).toBeNull(); // Dvorak
  });
  it("maps the editing shortcuts", () => {
    expect(captureAction(key({ key: "ئ", code: "KeyZ", ctrlKey: true }))).toBe("undo");
    expect(captureAction(key({ key: "y", code: "KeyY", ctrlKey: true, repeat: true }))).toBe("redo");
    expect(captureAction(key({ key: "z", code: "KeyW", ctrlKey: true }))).toBe("undo"); // AZERTY
    expect(captureAction(key({ key: "Delete" }))).toBe("delete");
    expect(captureAction(key({ key: "s", code: "KeyS", ctrlKey: true, repeat: true }))).toBeNull();
  });
  it("ignores held keys, text composition and other modifiers", () => {
    for (const o of [{ repeat: true }, { isComposing: true }, { altKey: true }, { shiftKey: true }, { ctrlKey: true }])
      expect(captureAction(key({ key: "Enter", ...o }))).toBeNull();
  });
  it("leaves editing keys to the text and blocks the browser's own", () => {
    for (const k of ["a", "c", "v", "x", "y", "z"]) expect(blockedWhileTyping(key({ key: k, ctrlKey: true }))).toBe(false);
    for (const k of ["s", "p", "r", "f"]) expect(blockedWhileTyping(key({ key: k, ctrlKey: true }))).toBe(true);
    expect(blockedWhileTyping(key({ key: "س", code: "KeyS", ctrlKey: true }))).toBe(true);
    expect(blockedWhileTyping(key({ key: "s" }))).toBe(false);
    expect(blockedWhileTyping(key({ key: "F5" }))).toBe(true);
  });
  it("records hotkeys", () => {
    expect(hotkeyFrom(key({ code: "ControlLeft", ctrlKey: true }))).toBeNull();
    expect(hotkeyFrom(key({ code: "KeyS", ctrlKey: true, altKey: true }))).toBe("Ctrl+Alt+KeyS");
    expect(hotkeyFrom(key({ code: "PrintScreen" }))).toBe("PrintScreen");
    for (const bad of [{ code: "KeyS" }, { code: "KeyS", shiftKey: true }, { code: "KeyS", ctrlKey: true, metaKey: true }, { code: "Escape", ctrlKey: true }])
      expect(hotkeyFrom(key(bad))).toBe("invalid");
    expect(hotkeyLabels("Ctrl+Shift+PrintScreen")).toEqual(["Ctrl", "Shift", "Print Screen"]);
    expect(hotkeyLabels("Alt+Digit1")).toEqual(["Alt", "1"]);
  });
});

it("names files by local time", () => {
  expect(defaultFileName(new Date(2026, 0, 31, 14, 5, 9))).toBe("Uni Snap 2026-01-31 14.05.09.png");
});
