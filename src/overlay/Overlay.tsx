/**
 * The frozen screen of one monitor: the image, the dimming, the selected area and its toolbar.
 * The selection is kept in physical pixels, so what is outlined is exactly what is exported.
 */
import { useCallback, useEffect, useLayoutEffect, useRef, useState } from "react";
import { usePrefs } from "@blueprint/settings/prefs";
import { t } from "@blueprint/shared/i18n";
import { Toaster, TooltipLayer } from "@blueprint/shared/overlays";
import { toast } from "@blueprint/shared/services";
import { cssToPixel, rectToCss, sizeToCss, type Point, type Rect, type Size } from "../lib/coords";
import { defaultFileName } from "../lib/filename";
import { captureAction, type CaptureAction } from "../lib/keys";
import { native, type CaptureStart } from "../lib/native";
import { placeLabel, placeToolbar } from "../lib/placement";
import { fromDrag, isClick, moveRect, resizeRect, type Handle } from "../lib/selection";
import { SelectionHandles } from "./SelectionHandles";
import { Toolbar } from "./Toolbar";

interface Drag {
  kind: "new" | "move" | Handle;
  from: Point;
  /** The selection before the drag. */
  before: Rect | null;
}

const twoFrames = () => new Promise<void>((done) => requestAnimationFrame(() => requestAnimationFrame(() => done())));

export function Overlay() {
  const canvas = useRef<HTMLCanvasElement>(null);
  const current = useRef(0);
  const drag = useRef<Drag | null>(null);
  const [cap, setCap] = useState<CaptureStart | null>(null);
  const [sel, setSel] = useState<Rect | null>(null);
  const [dragging, setDragging] = useState(false);
  const [busy, setBusy] = useState(false);

  const reset = useCallback(() => {
    drag.current = null;
    setSel(null);
    setDragging(false);
    setBusy(false);
  }, []);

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
      reset();
      setCap(s);
    });
    native.onEnd(async (session) => {
      const c = canvas.current;
      if (current.current === session && c) {
        c.width = c.height = 0; // also frees the image
        setCap(null);
        reset();
      }
      await twoFrames();
      void native.cleared(session);
    });
    native.onClaimed(reset);
  }, [reset]);

  // Runs after the image and the dimming are in the page, so the window never shows them half done.
  useLayoutEffect(() => {
    if (cap) void native.ready(cap.session);
  }, [cap]);

  const run = useCallback(async (action: CaptureAction) => {
    if (!cap || busy) return;
    if (action === "cancel") return void native.cancel(cap.session);
    if (!sel || drag.current) return;
    setBusy(true);
    try {
      if (action === "copy") await native.copy(cap.session, sel);
      else await native.save(cap.session, sel, defaultFileName(new Date()));
    } catch (e) {
      toast.error(t(action === "copy" ? "capture.copyFailed" : "capture.saveFailed", { e: String(e) }));
    }
    if (current.current === cap.session) setBusy(false);
  }, [cap, sel, busy]);

  useEffect(() => {
    const down = (e: KeyboardEvent) => {
      // Stops the browser's own keys, such as reload and print. Tab and Space still work the toolbar.
      if (e.code !== "Tab" && e.code !== "Space") e.preventDefault();
      const action = captureAction(e);
      if (action) void run(action);
    };
    const menu = (e: Event) => e.preventDefault();
    window.addEventListener("keydown", down);
    window.addEventListener("contextmenu", menu);
    return () => {
      window.removeEventListener("keydown", down);
      window.removeEventListener("contextmenu", menu);
    };
  }, [run]);

  const dpr = window.devicePixelRatio;
  const bounds: Size = cap ? { w: cap.width, h: cap.height } : { w: 1, h: 1 };
  const pixel = (e: React.PointerEvent) => cssToPixel({ x: e.clientX, y: e.clientY }, dpr, bounds);

  const onDown = (e: React.PointerEvent) => {
    if (!cap || busy || e.button !== 0 || drag.current) return;
    const kind = ((e.target as HTMLElement).dataset.drag ?? "new") as Drag["kind"];
    e.currentTarget.setPointerCapture(e.pointerId);
    if (kind === "new") native.claim();
    drag.current = { kind, from: pixel(e), before: sel };
    setDragging(true);
  };

  const onMove = (e: React.PointerEvent) => {
    const d = drag.current;
    if (!d) return;
    const to = pixel(e);
    if (d.kind === "new") setSel(isClick(d.from, to) ? null : fromDrag(d.from, to));
    else if (d.before) setSel(d.kind === "move" ? moveRect(d.before, d.from, to, bounds) : resizeRect(d.before, d.kind, d.from, to, bounds));
  };

  const onUp = () => {
    drag.current = null;
    setDragging(false);
  };

  const screen = sizeToCss(bounds, dpr);
  const box = sel && rectToCss(sel, dpr);
  return (
    <div className="fixed inset-0 touch-none" style={{ cursor: "crosshair" }} onPointerDown={onDown} onPointerMove={onMove} onPointerUp={onUp} onPointerCancel={onUp}>
      <canvas ref={canvas} width={0} height={0} className="absolute left-0 top-0 max-w-none" style={{ width: screen.w, height: screen.h }} hidden={!cap} />
      {cap && <Dim box={box} screen={screen} />}
      {cap && sel && box && (
        <>
          <SelectionHandles box={box} />
          <Floating sel={sel} box={box} screen={screen} toolbar={!dragging} busy={busy} onAction={run} />
        </>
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
