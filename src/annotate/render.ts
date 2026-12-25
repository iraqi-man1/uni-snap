/** Drawing. The screen and the export use the same code, so they always match. */
import type { Point, Rect } from "../lib/coords";
import { middleOf, outline } from "./arrow";
import type { Annotation, Arrow, Highlight, Pixelate } from "./objects";
import { mosaic, type Mosaic, type Pixels } from "./pixelate";
import { drawText } from "./text";

type Ctx = CanvasRenderingContext2D | OffscreenCanvasRenderingContext2D;

const HIGHLIGHT_ALPHA = 0.4;

/** Work done once per version of an object. */
const cache = new WeakMap<Annotation, unknown>();
function once<T>(o: Annotation, make: () => T): T {
  if (!cache.has(o)) cache.set(o, make());
  return cache.get(o) as T;
}

function arrowPath(o: Arrow, m: Point): Path2D {
  const p = new Path2D();
  outline(o.start, m, o.tip, o.width).points.forEach((q, i) => (i ? p.lineTo(q.x, q.y) : p.moveTo(q.x, q.y)));
  p.closePath();
  return p;
}

/** Smooth through the middles of the recorded points. */
function highlightPath({ points }: Highlight): Path2D {
  const p = new Path2D();
  p.moveTo(points[0].x, points[0].y);
  for (let i = 1; i < points.length - 1; i++) {
    const [a, b] = [points[i], points[i + 1]];
    p.quadraticCurveTo(a.x, a.y, (a.x + b.x) / 2, (a.y + b.y) / 2);
  }
  const last = points[points.length - 1];
  p.lineTo(last.x, last.y);
  return p;
}

function mosaicImage(o: Pixelate, src: Pixels): { m: Mosaic; image: OffscreenCanvas } | null {
  const m = mosaic(src, o, o.width);
  if (!m) return null;
  const image = new OffscreenCanvas(m.cols, m.rows);
  image.getContext("2d")!.putImageData(new ImageData(m.rgba, m.cols, m.rows), 0, 0);
  return { m, image };
}

/** `middle` is given only while an arrow's spring runs. Without it the settled shape is drawn. */
export function draw(ctx: Ctx, o: Annotation, src: Pixels, middle?: Point) {
  switch (o.type) {
    case "arrow":
      ctx.fillStyle = o.color;
      ctx.fill(middle ? arrowPath(o, middle) : once(o, () => arrowPath(o, middleOf(o))));
      return;
    case "rect": {
      // The line lies inside the edge, on whole pixels.
      const line = Math.min(Math.round(o.width), o.w / 2, o.h / 2);
      ctx.strokeStyle = o.color;
      ctx.lineWidth = line;
      ctx.lineJoin = "miter";
      ctx.strokeRect(o.x + line / 2, o.y + line / 2, o.w - line, o.h - line);
      return;
    }
    case "highlight":
      ctx.save();
      ctx.globalAlpha = HIGHLIGHT_ALPHA; // one stroke, so crossing itself does not darken it
      ctx.strokeStyle = o.color;
      ctx.lineWidth = o.width;
      ctx.lineCap = ctx.lineJoin = "round";
      ctx.stroke(once(o, () => highlightPath(o)));
      ctx.restore();
      return;
    case "text":
      return drawText(ctx, o);
    case "pixelate": {
      const made = once(o, () => mosaicImage(o, src));
      if (!made) return;
      const { m, image } = made;
      ctx.save();
      ctx.beginPath();
      ctx.rect(m.area.x, m.area.y, m.area.w, m.area.h);
      ctx.clip();
      ctx.imageSmoothingEnabled = false;
      ctx.drawImage(image, m.area.x, m.area.y, m.cols * m.block, m.rows * m.block);
      ctx.restore();
    }
  }
}

/** The finished image: the frozen pixels with every annotation in its settled shape on top. */
export function flatten(src: Pixels, area: Rect, list: Annotation[]): Uint8Array {
  // Keeps an alpha channel: an opaque canvas would smooth text in colour, unlike the screen.
  const ctx = new OffscreenCanvas(area.w, area.h).getContext("2d", { willReadFrequently: true })!;
  const image = new ImageData(area.w, area.h);
  for (let y = 0; y < area.h; y++) {
    const from = ((area.y + y) * src.width + area.x) * 4;
    image.data.set(src.data.subarray(from, from + area.w * 4), y * area.w * 4);
  }
  ctx.putImageData(image, 0, 0);
  ctx.translate(-area.x, -area.y);
  for (const o of list) draw(ctx, o, src);
  return new Uint8Array(ctx.getImageData(0, 0, area.w, area.h).data.buffer);
}
