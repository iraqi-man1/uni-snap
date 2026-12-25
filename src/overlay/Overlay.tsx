/**
 * The frozen screen of one monitor: the image, its annotations, the dimming, the selected area and
 * the toolbar.
 * The selection is kept in physical pixels, so what is outlined is exactly what is exported.
 */
import { useCallback, useEffect, useLayoutEffect, useRef, useState } from "react";
import { usePrefs } from "@blueprint/settings/prefs";
import { t } from "@blueprint/shared/i18n";
import { Toaster, TooltipLayer } from "@blueprint/shared/overlays";
import { toast } from "@blueprint/shared/services";
import { useEditor } from "../annotate/editor";
import { flatten } from "../annotate/render";
import type { Annotation } from "../annotate/objects";
import type { Pixels } from "../annotate/pixelate";
import { Stage } from "../annotate/stage";
import { loadFonts } from "../annotate/text";
import { cssToPixel, rectToCss, sizeToCss, type Point, type Rect, type Size } from "../lib/coords";
import { defaultFileName } from "../lib/filename";
import { blockedWhileTyping, captureAction, type CaptureAction } from "../lib/keys";
import { native, type CaptureStart } from "../lib/native";
import { placeLabel, placeToolbar } from "../lib/placement";
import { fromDrag, isClick, moveRect, resizeRect, type Handle } from "../lib/selection";
import { SelectionFrame } from "./SelectionFrame";
import { TextEditor } from "./TextEditor";
import { Toolbar } from "./Toolbar";

interface Drag {
  kind: "new" | "move" | Handle;
  from: Point;
  /** The selection before the drag. */
  before: Rect | null;
}

const twoFrames = () => new Promise<void>((done) => requestAnimationFrame(() => requestAnimationFrame(() => done())));

const textsOf = (list: Annotation[]) => list.map((o) => (o.type === "text" ? o.text : "")).join("");
const annotated = () => useEditor.getState().history.present.length > 0;

export function Overlay() {
  const [stage] = useState(() => new Stage());
  const layer = useRef<HTMLCanvasElement>(null);
  /** Another monitor holds annotations. */
  const locked = useRef(false);
  /** The frozen image, for pixelation and the export. */
  const pixels = useRef<Pixels | null>(null);
  const canvas = useRef<HTMLCanvasElement>(null);
  const current = useRef(0);
  const drag = useRef<Drag | null>(null);
  const [cap, setCap] = useState<CaptureStart | null>(null);
  const [sel, setSel] = useState<Rect | null>(null);
  const [dragging, setDragging] = useState(false);
  const [busy, setBusy] = useState(false);
  const [hover, setHover] = useState<string | null>(null);
  const tool = useEditor((s) => s.tool);

  const reset = useCallback(() => {
    drag.current = null;
    stage.abort();
    useEditor.getState().reset();
    setHover(null);
    setSel(null);
    setDragging(false);
    setBusy(false);
  }, [stage]);

  // Before the next paint, so the annotations are clipped to the area in the same frame.
  useLayoutEffect(() => stage.setArea(sel), [stage, sel]);

  // While this page holds annotations, a drag on another monitor must not discard them.
  useEffect(() => useEditor.subscribe((now, before) => {
    const has = now.history.present.length > 0;
    if (has !== before.history.present.length > 0) native.lock(has);
  }), []);

  // Text in letters not seen before may still be loading its font: draw again once it is there.
  const texts = useEditor((s) => textsOf(s.history.present));
  useEffect(() => void loadFonts(texts || undefined).then(() => stage.redraw()), [stage, texts]);

  useEffect(() => {
    native.onStart(async (s) => {
      if (current.current === s.session) return;
      current.current = s.session;
      const data = await native.frame(s.session).catch(() => null);
      const c = canvas.current;
      if (!data || !c || current.current !== s.session) return;
      c.width = s.width;
      c.height = s.height;
      c.getContext("2d", { alpha: false })!.putImageData(new ImageData(new Uint8ClampedArray(data), s.width, s.height), 0, 0);
      pixels.current = { data: new Uint8ClampedArray(data), width: s.width, height: s.height };
      stage.open(layer.current!, pixels.current);
      locked.current = false;
      reset();
      setCap(s);
    });
    native.onEnd(async (session) => {
      const c = canvas.current;
      if (current.current === session && c) {
        c.width = c.height = 0; // also frees the image
        pixels.current = null;
        stage.close();
        setCap(null);
        reset();
      }
      await twoFrames();
      void native.cleared(session);
    });
    native.onClaimed(reset);
    native.onLocked((v) => { locked.current = v; });
  }, [reset, stage]);

  // Runs after the image and the dimming are in the page, so the window never shows them half done.
  useLayoutEffect(() => {
    if (cap) void native.ready(cap.session);
  }, [cap]);

  const run = useCallback(async (action: CaptureAction) => {
    if (!cap || busy) return;
    // Esc first drops a drag in progress; it closes the capture only when nothing is being dragged.
    if (action === "cancel") return stage.abort() ? undefined : void native.cancel(cap.session);
    if (!sel || drag.current || stage.dragging) return;
    const editor = useEditor.getState();
    editor.finish(); // the toolbar can be used while typing
    if (action === "undo") return editor.undo();
    if (action === "redo") return editor.redo();
    if (action === "delete") return editor.remove();
    setBusy(true);
    try {
      // Without annotations the app crops its own original image.
      const list = useEditor.getState().history.present;
      const text = textsOf(list);
      if (text) await loadFonts(text);
      const image = list.length ? flatten(pixels.current!, sel, list) : null;
      if (action === "copy") await native.copy(cap.session, sel, image);
      else await native.save(cap.session, sel, image, defaultFileName(new Date()));
    } catch (e) {
      toast.error(t(action === "copy" ? "capture.copyFailed" : "capture.saveFailed", { e: String(e) }));
    }
    if (current.current === cap.session) setBusy(false);
  }, [cap, sel, busy, stage]);

  useEffect(() => {
    const down = (e: KeyboardEvent) => {
      const { editing, finish } = useEditor.getState();
      if (editing) {
        if (blockedWhileTyping(e)) e.preventDefault();
        if (e.key === "Escape" && !e.isComposing) finish();
        return;
      }
      // Stops the browser's own keys, such as reload and print. Tab and Space still work the toolbar.
      if (e.code !== "Tab" && e.code !== "Space") e.preventDefault();
      if (e.key === "Shift") stage.setSnap(true);
      const action = captureAction(e);
      if (action) void run(action);
    };
    const up = (e: KeyboardEvent) => { if (e.key === "Shift") stage.setSnap(false); };
    const menu = (e: Event) => e.preventDefault();
    window.addEventListener("keydown", down);
    window.addEventListener("keyup", up);
    window.addEventListener("contextmenu", menu);
    return () => {
      window.removeEventListener("keydown", down);
      window.removeEventListener("keyup", up);
      window.removeEventListener("contextmenu", menu);
    };
  }, [run, stage]);

  // The scale can change just as the window appears, after the image was drawn.
  const [dpr, setDpr] = useState(window.devicePixelRatio);
  useEffect(() => {
    const update = () => {
      setDpr(window.devicePixelRatio);
      stage.redraw();
    };
    window.addEventListener("resize", update);
    return () => window.removeEventListener("resize", update);
  }, [stage]);
  const bounds: Size = cap ? { w: cap.width, h: cap.height } : { w: 1, h: 1 };
  const pixel = (e: React.PointerEvent) => cssToPixel({ x: e.clientX, y: e.clientY }, dpr, bounds);

  /** Annotations use the exact pointer position, not whole pixels. */
  const point = (e: React.MouseEvent): Point => ({ x: e.clientX * dpr, y: e.clientY * dpr });

  const onDown = (e: React.PointerEvent) => {
    if (!cap || busy || e.button !== 0 || drag.current || stage.dragging) return;
    e.currentTarget.setPointerCapture(e.pointerId);
    if (stage.down(point(e), e.shiftKey)) return setHover(stage.cursor(point(e)));
    const kind = ((e.target as HTMLElement).dataset.drag ?? "new") as Drag["kind"];
    if (kind === "new") {
      // A new area would discard the annotations, here or on another monitor.
      if (annotated() || locked.current) return;
      native.claim();
    }
    drag.current = { kind, from: pixel(e), before: sel };
    setDragging(true);
  };

  const onMove = (e: React.PointerEvent) => {
    const d = drag.current;
    if (!d) {
      stage.move(point(e), e.shiftKey);
      return setHover(stage.cursor(point(e)));
    }
    const to = pixel(e);
    if (d.kind === "new") setSel(isClick(d.from, to) ? null : fromDrag(d.from, to));
    else if (d.before) setSel(d.kind === "move" ? moveRect(d.before, d.from, to, bounds) : resizeRect(d.before, d.kind, d.from, to, bounds));
  };

  const onUp = (e: React.PointerEvent) => {
    if (stage.dragging) {
      stage.up();
      setHover(stage.cursor(point(e)));
    }
    drag.current = null;
    setDragging(false);
  };

  const screen = sizeToCss(bounds, dpr);
  const box = sel && rectToCss(sel, dpr);
  return (
    <div className="fixed inset-0 touch-none" style={{ cursor: hover ?? "crosshair" }}
      onPointerDown={onDown} onPointerMove={onMove} onPointerUp={onUp} onPointerCancel={onUp} onDoubleClick={(e) => stage.doubleClick(point(e))}
      onMouseDown={(e) => e.preventDefault() /* keeps the focus in a text that was just opened */}>
      <canvas ref={canvas} width={0} height={0} className="absolute left-0 top-0 max-w-none" style={{ width: screen.w, height: screen.h }} hidden={!cap} />
      {cap && <Dim box={box} screen={screen} />}
      {cap && sel && box && <SelectionFrame box={box} handles={tool === "select"} cursor={hover} />}
      <canvas ref={layer} width={0} height={0} data-testid="annotations" className="pointer-events-none absolute left-0 top-0 max-w-none" style={{ width: screen.w, height: screen.h }} hidden={!cap} />
      {cap && <TextEditor />}
      {cap && sel && box && (
        <Floating sel={sel} box={box} screen={screen} toolbar={!dragging} busy={busy} onAction={run} />
      )}
      <Toaster />
      <TooltipLayer />
    </div>
  );
}

/** One shape with a hole. Four separate rectangles would show thin seams at 125% and 150%. */
function Dim({ box, screen }: { box: Rect | null; screen: Size }) {
  const hole = box ? `M${box.x} ${box.y}h${box.w}v${box.h}h${-box.w}z` : "";
  return <div className="snap-dim" style={{ inset: 0, clipPath: `path(evenodd, "M0 0H${screen.w}V${screen.h}H0z${hole}")` }} />;
}

/** The size label and the toolbar. They are measured first, then placed before the page paints. */
function Floating({ sel, box, screen, toolbar, busy, onAction }: {
  sel: Rect; box: Rect; screen: Size; toolbar: boolean; busy: boolean; onAction: (a: CaptureAction) => void;
}) {
  const rtl = usePrefs((s) => s.lang) === "ar";
  const bar = useRef<HTMLDivElement>(null);
  const label = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => {
    const put = (el: HTMLElement, p: Point) => { el.style.left = `${p.x}px`; el.style.top = `${p.y}px`; };
    let taken: Rect | null = null;
    if (bar.current) {
      const size = { w: bar.current.offsetWidth, h: bar.current.offsetHeight };
      const at = placeToolbar(box, size, screen, rtl);
      put(bar.current, at);
      taken = { ...at, ...size };
    }
    if (label.current) put(label.current, placeLabel(box, { w: label.current.offsetWidth, h: label.current.offsetHeight }, screen, rtl, taken));
  });
  return (
    <>
      <div ref={label} dir="ltr" data-testid="size" className="tabular pointer-events-none absolute rounded-md border border-border bg-surface px-2 py-0.5 text-[12px] font-medium text-fg shadow-md">
        {sel.w} × {sel.h}
      </div>
      {toolbar && <Toolbar ref={bar} busy={busy} onAction={onAction} />}
    </>
  );
}
