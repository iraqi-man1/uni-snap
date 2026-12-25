/**
 * Text layout. The editor is a normal text box and the canvas draws the finished text, so both take
 * their direction, font and line height from here. The browser shapes Arabic letters in both.
 */
import type { Point, Rect } from "../lib/coords";

export type Dir = "rtl" | "ltr";
export interface TextShape extends Point { text: string; width: number }

export const FONT_FAMILY = '"IBM Plex Sans Arabic", "Segoe UI", Tahoma, sans-serif';
export const FONT_WEIGHT = 600;
export const LINE_HEIGHT = 1.5;

export const fontOf = (px: number) => `${FONT_WEIGHT} ${px}px ${FONT_FAMILY}`;

const RTL = /[\p{Script=Arabic}\p{Script=Hebrew}\p{Script=Syriac}\p{Script=Thaana}\p{Script=Nko}]/u;

/** Direction of the first letter, as the Unicode rules ask. Digits and signs do not count. */
export function directionOf(text: string, fallback: Dir): Dir {
  const letter = /\p{L}/u.exec(text);
  return letter ? (RTL.test(letter[0]) ? "rtl" : "ltr") : fallback;
}

/** Drops empty lines around the text, but keeps those inside. */
export const tidy = (text: string) => text.replace(/\r\n?/g, "\n").replace(/^\s*\n|\s+$/g, "");

let ctx: OffscreenCanvasRenderingContext2D | null = null;
function measurer(px: number) {
  ctx ??= new OffscreenCanvas(1, 1).getContext("2d")!;
  ctx.font = fontOf(px);
  return ctx;
}

/** The space the text takes up. */
export function textBox(o: TextShape): Rect {
  const c = measurer(o.width);
  const lines = o.text.split("\n");
  const w = Math.max(1, ...lines.map((l) => c.measureText(l).width));
  return { x: directionOf(o.text, "ltr") === "rtl" ? o.x - w : o.x, y: o.y, w, h: lines.length * o.width * LINE_HEIGHT };
}

export function drawText(c: CanvasRenderingContext2D | OffscreenCanvasRenderingContext2D, o: TextShape & { color: string }) {
  const dir = directionOf(o.text, "ltr");
  c.save();
  c.font = fontOf(o.width);
  c.fillStyle = o.color;
  c.textAlign = dir === "rtl" ? "right" : "left";
  c.textBaseline = "alphabetic";
  // The same place where a line box of this height puts its baseline.
  const { fontBoundingBoxAscent: up, fontBoundingBoxDescent: down } = c.measureText("");
  const line = o.width * LINE_HEIGHT;
  o.text.split("\n").forEach((text, i) => {
    // The block sits on one side, but each line reads in its own direction.
    c.direction = directionOf(text, dir);
    c.fillText(text, o.x, o.y + i * line + (line - up - down) / 2 + up);
  });
  c.restore();
}

/** Canvas text falls back to another font until this one is loaded. */
export async function loadFonts(text = "أ A"): Promise<void> {
  await document.fonts.load(fontOf(20), text).catch(() => {});
}
