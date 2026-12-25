/**
 * The canvas over the frozen image. It works outside React: a drag changes a draft and asks for one
 * redraw, so nothing else on the page is touched. The draft becomes an undo step when the drag ends.
 * All positions are the monitor's physical pixels.
 */
import { reduceMotion } from "@blueprint/motion";
import { cssToPixel, type Point, type Rect, type Size } from "../lib/coords";
import { fromDrag, isClick } from "../lib/selection";
import { DEFAULT_BEND, distance, handleAt, middleOf, STRAIGHT } from "./arrow";
import { newId, useEditor, widthOf } from "./editor";
import { handlesOf, moveHandle, objectAt, put, translate, type Annotation, type AnyHandle, type Arrow, type Kind } from "./objects";
import type { Pixels } from "./pixelate";
import { draw } from "./render";
import { springAt, stepSpring, type Spring } from "./spring";
import { LINE_HEIGHT, textBox } from "./text";

/** CSS pixels: how far from a handle or a body the pointer still grabs it. */
const HANDLE_REACH = 14;
const BODY_REACH = 10;
const HANDLE_RADIUS = 5;
/** CSS pixels: a shorter drag is a click and draws nothing. */
const MIN_LENGTH = 5;
/** CSS pixels between recorded points of a highlighter stroke. */
const POINT_STEP = 2;

/** The handle under a pointer. For arrows a tie goes to the tip, see handleAt. */
function grab(o: Annotation, p: Point, reach: number, middle: Point | undefined): AnyHandle | null {
  if (o.type === "arrow") return handleAt(p, o.start, middle ?? middleOf(o), o.tip, reach);
  let best: AnyHandle | null = null;
  let least = reach;
  for (const [h, at] of handlesOf(o)) if (distance(p, at) < least) [best, least] = [h, distance(p, at)];
  return best;
}

const CURSOR: Partial<Record<AnyHandle, string>> = {
  nw: "nwse-resize", se: "nwse-resize", ne: "nesw-resize", sw: "nesw-resize", n: "ns-resize", s: "ns-resize", e: "ew-resize", w: "ew-resize",
};

interface Drag {
  kind: AnyHandle | "body" | "draw";
  from: Point;
  /** From the pointer to the handle, so grabbing a handle off-centre does not make it jump. */
  grip: Point;
  before: Annotation;
  pointer: Point;
  snap: boolean;
}

export class Stage {
  private ctx: CanvasRenderingContext2D | null = null;
  private src: Pixels | null = null;
  private area: Rect | null = null;
  private drag: Drag | null = null;
  private draft: Annotation | null = null;
  /** Middle handles still on their way to their settled place, by object. */
  private springs = new Map<number, Spring>();
  private frame = 0;
  private last = 0;

  constructor() {
    useEditor.subscribe((now, before) => {
      // Undo, redo and delete show at once; a spring belongs to the change they replace.
      if (now.history.present !== before.history.present && !this.committing) this.springs.clear();
      this.redraw();
    });
  }
  private committing = false;

  open(canvas: HTMLCanvasElement, src: Pixels) {
    this.close();
    this.src = src;
    canvas.width = src.width;
    canvas.height = src.height;
    this.ctx = canvas.getContext("2d");
  }

  /** Also frees the canvas memory. */
  close() {
    cancelAnimationFrame(this.frame);
    this.frame = 0;
    this.drag = this.draft = null;
    this.springs.clear();
    if (this.ctx) this.ctx.canvas.width = this.ctx.canvas.height = 0;
    this.ctx = this.src = null;
    this.area = null;
  }

  private get bounds(): Size {
    return { w: this.src?.width ?? 1, h: this.src?.height ?? 1 };
  }

  setArea(area: Rect | null) {
    this.area = area;
    this.redraw();
  }

  get dragging() {
    return this.drag !== null;
  }

  private get dpr() {
    return window.devicePixelRatio;
  }

  private get selected(): Annotation | null {
    const { history, selected } = useEditor.getState();
    return history.present.find((o) => o.id === selected) ?? null;
  }

  private hit(p: Point): { kind: AnyHandle | "body"; o: Annotation } | null {
    const o = this.selected;
    const handle = o && grab(o, p, HANDLE_REACH * this.dpr, this.springs.get(o.id)?.pos);
    if (handle) return { kind: handle, o };
    const { tool, history } = useEditor.getState();
    if (tool !== "select") return null;
    const body = objectAt(history.present, p, BODY_REACH * this.dpr);
    return body && { kind: "body", o: body };
  }

  /** The text under a pointer, for editing it again. */
  private textAt(p: Point) {
    const o = objectAt(useEditor.getState().history.present, p, 0);
    return o?.type === "text" ? o : null;
  }

  private inArea(p: Point) {
    const a = this.area;
    return !!a && p.x >= a.x && p.y >= a.y && p.x < a.x + a.w && p.y < a.y + a.h;
  }

  /** The cursor for a hovered object, or null when the stage has nothing there. */
  cursor(p: Point): string | null {
    const { tool } = useEditor.getState();
    const kind = this.drag?.kind ?? (this.area && this.hit(p)?.kind);
    if (kind === "body") return "move";
    if (kind && kind !== "draw") return CURSOR[kind] ?? (this.drag ? "grabbing" : "grab");
    if (tool === "select") return null;
    return kind !== "draw" && !this.inArea(p) ? "default" : tool === "text" ? "text" : "crosshair";
  }

  /** Returns true when the stage takes the pointer. */
  down(p: Point, snap: boolean): boolean {
    if (!this.area) return false;
    const { tool, editing, finish, edit, select, styles } = useEditor.getState();
    // A click outside the text being typed only ends typing.
    if (editing) {
      finish();
      return true;
    }
    const start = { from: p, pointer: p, snap };
    const hit = this.hit(p);
    if (hit) {
      const { kind, o } = hit;
      const middle = this.springs.get(o.id)?.pos;
      const at = kind === "body" ? p : handlesOf(o, middle).find(([h]) => h === kind)![1];
      this.drag = { ...start, kind, grip: { x: at.x - p.x, y: at.y - p.y }, before: o };
      // Take hold of the bend where it is seen now, not where its spring was heading.
      this.draft = kind === "middle" && middle ? moveHandle(o, "middle", at, false, this.bounds) : o;
      if (kind === "middle" || kind === "body") this.springs.delete(o.id);
      select(o.id);
      return true;
    }
    select(null);
    if (tool === "select") return false;
    if (!this.inArea(p)) return true;
    const { color, size } = styles[tool];
    const base = { id: newId(), color, width: widthOf(tool, size) };
    if (tool === "text") {
      edit(this.textAt(p) ?? { ...base, type: "text", text: "", x: p.x, y: p.y - (base.width * LINE_HEIGHT) / 2 });
      return true;
    }
    this.drag = { ...start, kind: "draw", grip: { x: 0, y: 0 }, before: this.create(tool, base, p) };
    return true;
  }

  private create(kind: Exclude<Kind, "text">, base: Pick<Annotation, "id" | "color" | "width">, p: Point): Annotation {
    switch (kind) {
      case "arrow": return { ...base, type: kind, start: p, tip: p, bend: DEFAULT_BEND };
      case "highlight": return { ...base, type: kind, points: [p] };
      default: return { ...base, type: kind, ...fromDrag(this.pixel(p), this.pixel(p)) };
    }
  }

  private pixel(p: Point): Point {
    return cssToPixel(p, 1, this.bounds);
  }

  move(p: Point, snap: boolean) {
    const d = this.drag;
    if (!d || (p.x === d.pointer.x && p.y === d.pointer.y && snap === d.snap)) return;
    d.pointer = p;
    d.snap = snap;
    const o = this.draft ?? d.before;
    if (d.kind === "body") this.draft = translate(d.before, p.x - d.from.x, p.y - d.from.y);
    else if (d.kind === "draw" && o.type === "highlight") {
      if (distance(o.points[o.points.length - 1], p) >= POINT_STEP * this.dpr) this.draft = { ...o, points: [...o.points, p] };
    } else if (d.kind === "draw" && o.type !== "arrow") {
      const [a, b] = [this.pixel(d.from), this.pixel(p)];
      this.draft = isClick(a, b) ? null : ({ ...o, ...fromDrag(a, b) } as Annotation);
    } else {
      const handle = d.kind === "draw" ? "tip" : (d.kind as AnyHandle);
      const to = { x: p.x + d.grip.x, y: p.y + d.grip.y };
      if (o.type === "arrow") {
        // The spring starts from the bend as it is on screen now.
        if (handle !== "middle" && !this.springs.has(o.id) && !reduceMotion()) this.springs.set(o.id, springAt(middleOf(o)));
        this.draft = moveHandle(o, handle, to, snap, this.bounds);
      } else this.draft = moveHandle(d.before, handle, to, snap, this.bounds);
    }
    this.redraw();
  }

  /** Shift was pressed or released while the pointer rests. */
  setSnap(snap: boolean) {
    if (this.drag) this.move(this.drag.pointer, snap);
  }

  up() {
    const { drag, draft } = this;
    this.drag = this.draft = null;
    if (!drag || !draft) return;
    const short =
      drag.kind === "draw" &&
      ((draft.type === "arrow" && distance(draft.start, draft.tip) < MIN_LENGTH * this.dpr) ||
        (draft.type === "highlight" && draft.points.length < 2));
    if (short) {
      this.springs.delete(draft.id);
      return this.redraw();
    }
    this.commit(draft);
  }

  /** Drops the drag in progress. Returns false when there was none. */
  abort(): boolean {
    if (!this.drag) return false;
    this.springs.delete(this.drag.before.id);
    this.drag = this.draft = null;
    this.redraw();
    return true;
  }

  /** Double-clicking a text edits it; double-clicking an arrow's middle handle makes it straight. */
  doubleClick(p: Point) {
    const o = this.selected;
    if (o?.type === "text" && this.textAt(p) === o) return useEditor.getState().edit(o);
    if (o?.type !== "arrow" || grab(o, p, HANDLE_REACH * this.dpr, this.springs.get(o.id)?.pos) !== "middle") return;
    this.springs.delete(o.id);
    if (o.bend.across !== STRAIGHT.across || o.bend.along !== STRAIGHT.along) this.commit({ ...o, bend: STRAIGHT });
  }

  private commit(o: Annotation) {
    this.committing = true; // keeps a running spring alive
    useEditor.getState().commit(o);
    this.committing = false;
  }

  redraw() {
    if (!this.ctx || this.frame) return;
    this.last = performance.now();
    this.frame = requestAnimationFrame(this.paint);
  }

  private paint = (now: number) => {
    this.frame = 0;
    const { ctx, src, area } = this;
    if (!ctx || !src) return;
    const { history, editing } = useEditor.getState();
    // A text being typed is shown by its editor instead.
    const present = editing ? history.present.filter((o) => o.id !== editing.id) : history.present;
    const list = this.draft ? put(present, this.draft) : present;

    // The loop runs only while a spring moves.
    const elapsed = Math.max(0, now - this.last) / 1000;
    this.last = now;
    for (const [id, s] of this.springs) {
      const o = list.find((x): x is Arrow => x.id === id && x.type === "arrow");
      if (!o || stepSpring(s, middleOf(o), elapsed)) this.springs.delete(id);
    }
    if (this.springs.size) this.frame = requestAnimationFrame(this.paint);

    ctx.clearRect(0, 0, ctx.canvas.width, ctx.canvas.height);
    if (!area) return;
    ctx.save();
    ctx.beginPath();
    ctx.rect(area.x, area.y, area.w, area.h);
    ctx.clip();
    for (const o of list) draw(ctx, o, src, this.springs.get(o.id)?.pos);
    ctx.restore();

    const active = this.draft ?? this.selected;
    if (active) this.handles(ctx, active);
  };

  private handles(ctx: CanvasRenderingContext2D, o: Annotation) {
    const accent = getComputedStyle(document.documentElement).getPropertyValue("--accent");
    ctx.lineWidth = 1.5 * this.dpr;
    if (o.type === "text" || o.type === "highlight") {
      const pad = 4 * this.dpr + (o.type === "highlight" ? o.width / 2 : 0);
      const b = o.type === "text" ? textBox(o) : boxOf(o.points);
      ctx.save();
      ctx.strokeStyle = accent;
      ctx.setLineDash([4 * this.dpr, 3 * this.dpr]);
      ctx.strokeRect(b.x - pad, b.y - pad, b.w + 2 * pad, b.h + 2 * pad);
      ctx.restore();
    }
    for (const [name, at] of handlesOf(o, this.springs.get(o.id)?.pos)) {
      const filled = name === "middle";
      ctx.beginPath();
      ctx.arc(at.x, at.y, HANDLE_RADIUS * this.dpr, 0, Math.PI * 2);
      ctx.fillStyle = filled ? accent : "white";
      ctx.strokeStyle = filled ? "white" : accent;
      ctx.fill();
      ctx.stroke();
    }
  }
}

function boxOf(points: Point[]): Rect {
  const [xs, ys] = [points.map((p) => p.x), points.map((p) => p.y)];
  const [x, y] = [Math.min(...xs), Math.min(...ys)];
  return { x, y, w: Math.max(...xs) - x, h: Math.max(...ys) - y };
}
