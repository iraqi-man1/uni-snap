/** Pixelation. Every block becomes one flat colour, so the original pixels are not in the result. */
import type { Rect } from "../lib/coords";

/** The frozen image of a monitor: RGBA rows. */
export interface Pixels { data: Uint8ClampedArray; width: number; height: number }
export interface Mosaic { cols: number; rows: number; block: number; rgba: Uint8ClampedArray<ArrayBuffer>; area: Rect }

/** At most this many samples per side of a block: fast enough to redo while dragging on a 4K screen. */
const SAMPLES = 8;

/**
 * Average colour of each block. Blocks start at the area's corner, and the last ones may be cut off.
 * A cut-off block still averages a full block of the image: the average of a one pixel wide strip
 * would show nearly the original pixels.
 */
export function mosaic(src: Pixels, r: Rect, size: number): Mosaic | null {
  const block = Math.max(2, Math.round(size));
  const x0 = Math.max(0, Math.floor(r.x));
  const y0 = Math.max(0, Math.floor(r.y));
  const x1 = Math.min(src.width, Math.ceil(r.x + r.w));
  const y1 = Math.min(src.height, Math.ceil(r.y + r.h));
  if (x1 <= x0 || y1 <= y0) return null;
  const cols = Math.ceil((x1 - x0) / block);
  const rows = Math.ceil((y1 - y0) / block);
  const rgba = new Uint8ClampedArray(cols * rows * 4);
  const step = Math.max(1, Math.floor(block / SAMPLES));
  for (let row = 0; row < rows; row++)
    for (let col = 0; col < cols; col++) {
      const left = Math.max(0, Math.min(x0 + col * block, src.width - block));
      const top = Math.max(0, Math.min(y0 + row * block, src.height - block));
      let [red, green, blue, n] = [0, 0, 0, 0];
      for (let y = top; y < Math.min(top + block, src.height); y += step)
        for (let x = left; x < Math.min(left + block, src.width); x += step) {
          const i = (y * src.width + x) * 4;
          red += src.data[i];
          green += src.data[i + 1];
          blue += src.data[i + 2];
          n++;
        }
      rgba.set([red / n, green / n, blue / n, 255], (row * cols + col) * 4);
    }
  return { cols, rows, block, rgba, area: { x: x0, y: y0, w: x1 - x0, h: y1 - y0 } };
}
