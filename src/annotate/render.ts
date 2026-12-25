/** Drawing. The screen and the export use the same code, so they always match. */
import type { Point, Rect } from "../lib/coords";
import { middleOf, outline } from "./arrow";
import type { Annotation } from "./objects";

type Ctx = CanvasRenderingContext2D | OffscreenCanvasRenderingContext2D;

const cache = new WeakMap<Annotation, Path2D>();

function path(o: Annotation, m: Point): Path2D {
  const p = new Path2D();
  outline(o.start, m, o.tip, o.width).points.forEach((q, i) => (i ? p.lineTo(q.x, q.y) : p.moveTo(q.x, q.y)));
  p.closePath();
  return p;
}

/** `middle` is given only while the arrow's spring runs. Without it the settled shape is drawn. */
export function draw(ctx: Ctx, o: Annotation, middle?: Point) {
  let p = middle ? path(o, middle) : cache.get(o);
  if (!p) cache.set(o, (p = path(o, middleOf(o))));
  ctx.fillStyle = o.color;
  ctx.fill(p);
}

/** The finished image: the frozen pixels with every annotation in its settled shape on top. */
export function flatten(frame: HTMLCanvasElement, area: Rect, list: Annotation[]): Uint8Array {
  const ctx = new OffscreenCanvas(area.w, area.h).getContext("2d", { alpha: false, willReadFrequently: true })!;
  ctx.drawImage(frame, area.x, area.y, area.w, area.h, 0, 0, area.w, area.h);
  ctx.translate(-area.x, -area.y);
  for (const o of list) draw(ctx, o);
  return new Uint8Array(ctx.getImageData(0, 0, area.w, area.h).data.buffer);
}
