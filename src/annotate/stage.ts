/**
 * The canvas over the frozen image. It works outside React: a drag changes a draft and asks for one
 * redraw, so nothing else on the page is touched. The draft becomes an undo step when the drag ends.
 * All positions are the monitor's physical pixels.
 */
import { reduceMotion } from "@blueprint/motion";
import type { Point, Rect } from "../lib/coords";
import { DEFAULT_BEND, distance, handleAt, middleOf, STRAIGHT, type ArrowHandle } from "./arrow";
import { strokeWidth, useEditor } from "./editor";
import { moveHandle, objectAt, put, translate, type Annotation } from "./objects";
import { draw } from "./render";
import { springAt, stepSpring, type Spring } from "./spring";

/** CSS pixels: how far from a handle or a body the pointer still grabs it. */
const HANDLE_REACH = 14;
const BODY_REACH = 10;
const HANDLE_RADIUS = 5;
/** CSS pixels: a shorter drag is a click and draws nothing. */
const MIN_ARROW = 5;

interface Drag {
  kind: ArrowHandle | "body" | "draw";
  from: Point;
  /** From the pointer to the handle, so grabbing a handle off-centre does not make it jump. */
  grip: Point;
  before: Annotation;
  pointer: Point;
  snap: boolean;
}

export class Stage {
  private ctx: CanvasRenderingContext2D | null = null;
  private area: Rect | null = null;
  private drag: Drag | null = null;
  private draft: Annotation | null = null;
  /** Middle handles still on their way to their settled place, by object. */
  private springs = new Map<number, Spring>();
  private frame = 0;
  private last = 0;
  private nextId = 1;

  constructor() {
    useEditor.subscribe((now, before) => {
      // Undo, redo and delete show at once; a spring belongs to the change they replace.
      if (now.history.present !== before.history.present && !this.committing) this.springs.clear();
      this.redraw();
    });
  }
  private committing = false;

  open(canvas: HTMLCanvasElement, width: number, height: number) {
    this.close();
    canvas.width = width;
    canvas.height = height;
    this.ctx = canvas.getContext("2d");
  }

  /** Also frees the canvas memory. */
  close() {
    cancelAnimationFrame(this.frame);
    this.frame = 0;
    this.drag = this.draft = null;
    this.springs.clear();
    if (this.ctx) this.ctx.canvas.width = this.ctx.canvas.height = 0;
    this.ctx = null;
    this.area = null;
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

  private middle(o: Annotation): Point {
    return this.springs.get(o.id)?.pos ?? middleOf(o);
  }

  private hit(p: Point): { kind: ArrowHandle | "body"; o: Annotation } | null {
    const o = this.selected;
    const handle = o && handleAt(p, o.start, this.middle(o), o.tip, HANDLE_REACH * this.dpr);
    if (handle) return { kind: handle, o };
    if (useEditor.getState().tool !== "select") return null;
    const body = objectAt(useEditor.getState().history.present, p, BODY_REACH * this.dpr);
    return body && { kind: "body", o: body };
  }

  private inArea(p: Point) {
    const a = this.area;
    return !!a && p.x >= a.x && p.y >= a.y && p.x < a.x + a.w && p.y < a.y + a.h;
  }

  /** The cursor for a hovered object, or null when the stage has nothing there. */
  cursor(p: Point): string | null {
    if (this.drag) return this.drag.kind === "draw" ? "crosshair" : "grabbing";
    const hit = this.area && this.hit(p);
    if (hit) return hit.kind === "body" ? "move" : "grab";
    return useEditor.getState().tool === "arrow" ? (this.inArea(p) ? "crosshair" : "default") : null;
  }

  /** Returns true when the stage takes the drag. */
  down(p: Point, snap: boolean): boolean {
    if (!this.area) return false;
    const { tool, color, size, select } = useEditor.getState();
    const hit = this.hit(p);
    if (hit) {
      const { kind, o } = hit;
      const at = kind === "body" ? p : kind === "middle" ? this.middle(o) : o[kind];
      this.drag = { kind, from: p, grip: { x: at.x - p.x, y: at.y - p.y }, before: o, pointer: p, snap };
      if (kind === "middle") {
        // Take hold of the bend where it is seen now, not where its spring was heading.
        this.draft = this.springs.has(o.id) ? moveHandle(o, "middle", at, false) : o;
        this.springs.delete(o.id);
      } else {
        if (kind === "body") this.springs.delete(o.id);
        this.draft = o;
      }
      select(o.id);
      return true;
    }
    select(null);
    if (tool !== "arrow") return false;
    if (this.inArea(p)) {
      const o: Annotation = { id: this.nextId++, type: "arrow", color, width: strokeWidth(size), start: p, tip: p, bend: DEFAULT_BEND };
      this.drag = { kind: "draw", from: p, grip: { x: 0, y: 0 }, before: o, pointer: p, snap };
    }
    return true;
  }

  move(p: Point, snap: boolean) {
    const d = this.drag;
    if (!d || (p.x === d.pointer.x && p.y === d.pointer.y && snap === d.snap)) return;
    d.pointer = p;
    d.snap = snap;
    if (d.kind === "body") this.draft = translate(d.before, p.x - d.from.x, p.y - d.from.y);
    else {
      const handle = d.kind === "draw" ? "tip" : d.kind;
      const o = this.draft ?? d.before;
      // The spring starts from the bend as it is on screen now.
      if (handle !== "middle" && !this.springs.has(o.id) && !reduceMotion()) this.springs.set(o.id, springAt(middleOf(o)));
      this.draft = moveHandle(o, handle, { x: p.x + d.grip.x, y: p.y + d.grip.y }, snap);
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
    if (drag.kind === "draw") {
      if (distance(draft.start, draft.tip) < MIN_ARROW * this.dpr) {
        this.springs.delete(draft.id);
        return this.redraw();
      }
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

  /** Double-clicking the middle handle makes the arrow straight. */
  doubleClick(p: Point) {
    const o = this.selected;
    if (!o || handleAt(p, o.start, this.middle(o), o.tip, HANDLE_REACH * this.dpr) !== "middle") return;
    this.springs.delete(o.id);
    if (o.bend.across !== STRAIGHT.across || o.bend.along !== STRAIGHT.along) this.commit({ ...o, bend: STRAIGHT });
  }

  private commit(o: Annotation) {
    this.committing = true; // keeps a running spring alive
    useEditor.getState().commit(o);
    this.committing = false;
  }

  private redraw() {
    if (!this.ctx || this.frame) return;
    this.last = performance.now();
    this.frame = requestAnimationFrame(this.paint);
  }

  private paint = (now: number) => {
    this.frame = 0;
    const { ctx, area } = this;
    if (!ctx) return;
    const present = useEditor.getState().history.present;
    const list = this.draft ? put(present, this.draft) : present;

    // The loop runs only while a spring moves.
    const elapsed = Math.max(0, now - this.last) / 1000;
    this.last = now;
    for (const [id, s] of this.springs) {
      const o = list.find((x) => x.id === id);
      if (!o || stepSpring(s, middleOf(o), elapsed)) this.springs.delete(id);
    }
    if (this.springs.size) this.frame = requestAnimationFrame(this.paint);

    ctx.clearRect(0, 0, ctx.canvas.width, ctx.canvas.height);
    if (!area) return;
    ctx.save();
    ctx.beginPath();
    ctx.rect(area.x, area.y, area.w, area.h);
    ctx.clip();
    for (const o of list) draw(ctx, o, this.springs.get(o.id)?.pos);
    ctx.restore();

    const active = this.draft ?? this.selected;
    if (active) this.handles(ctx, active);
  };

  private handles(ctx: CanvasRenderingContext2D, o: Annotation) {
    const r = HANDLE_RADIUS * this.dpr;
    const accent = getComputedStyle(document.documentElement).getPropertyValue("--accent");
    for (const [at, hollow] of [[o.start, false], [o.tip, false], [this.middle(o), true]] as const) {
      ctx.beginPath();
      ctx.arc(at.x, at.y, r, 0, Math.PI * 2);
      ctx.fillStyle = hollow ? accent : "white";
      ctx.strokeStyle = hollow ? "white" : accent;
      ctx.lineWidth = 1.5 * this.dpr;
      ctx.fill();
      ctx.stroke();
    }
  }
}
