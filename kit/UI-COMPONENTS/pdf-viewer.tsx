import { useEffect, useRef, useState } from "react";
import { Minus, Plus } from "lucide-react";
import { useT } from "@blueprint/shared/i18n";

type PdfDoc = { numPages: number; getPage: (n: number) => Promise<PdfPage>; loadingTask?: { destroy: () => Promise<void> } };
type PdfPage = { getViewport: (o: { scale: number }) => { width: number; height: number }; render: (o: { canvasContext: CanvasRenderingContext2D; viewport: unknown; canvas: HTMLCanvasElement }) => { promise: Promise<void> } };

/**
 * PDF viewer (pdf.js, bundled locally): pages on a desk, zoom and page counter, no browser PDF chrome.
 * Needs the pdfjs-dist package in the app. Use it for any attachment preview.
 */
export function PdfViewer({ blob, onPage }: { blob: Blob; onPage?: (n: number) => void }) {
  const t = useT();
  const [doc, setDoc] = useState<PdfDoc | null>(null);
  const [scale, setScale] = useState(1.1);
  const [page, setPage] = useState(1);
  const [err, setErr] = useState<string | null>(null);
  const wrap = useRef<HTMLDivElement>(null);

  useEffect(() => {
    let d: PdfDoc | null = null;
    let dead = false;
    (async () => {
      try {
        const pdfjs = await import("pdfjs-dist");
        const worker = await import("pdfjs-dist/build/pdf.worker.min.mjs?url");
        pdfjs.GlobalWorkerOptions.workerSrc = worker.default;
        const data = new Uint8Array(await blob.arrayBuffer());
        d = (await pdfjs.getDocument({ data }).promise) as unknown as PdfDoc;
        if (!dead) setDoc(d);
      } catch (e) {
        if (!dead) setErr(String(e));
      }
    })();
    return () => { dead = true; d?.loadingTask?.destroy().catch(() => {}); };
  }, [blob]);

  // Render every page into its canvas whenever the zoom changes.
  useEffect(() => {
    if (!doc || !wrap.current) return;
    let cancelled = false;
    const dpr = window.devicePixelRatio || 1;
    (async () => {
      for (let n = 1; n <= doc.numPages && !cancelled; n++) {
        const p = await doc.getPage(n);
        const vp = p.getViewport({ scale: scale * dpr });
        const c = wrap.current?.querySelector<HTMLCanvasElement>(`canvas[data-p="${n}"]`);
        if (!c) continue;
        c.width = vp.width;
        c.height = vp.height;
        c.style.width = `${vp.width / dpr}px`;
        c.style.height = `${vp.height / dpr}px`;
        await p.render({ canvasContext: c.getContext("2d")!, viewport: vp, canvas: c }).promise.catch(() => {});
      }
    })();
    return () => { cancelled = true; };
  }, [doc, scale]);

  const onScroll = () => {
    const w = wrap.current;
    if (!w) return;
    const mid = w.scrollTop + w.clientHeight / 3;
    const pages = Array.from(w.querySelectorAll<HTMLElement>("canvas[data-p]"));
    const cur = pages.findLast((c) => c.offsetTop <= mid);
    if (cur) { setPage(Number(cur.dataset.p)); onPage?.(Number(cur.dataset.p)); }
  };

  if (err) return <div className="p-6 text-center text-[13px] text-danger" dir="ltr">{err}</div>;
  return (
    <div className="relative h-[70vh] w-full">
      <div ref={wrap} onScroll={onScroll} className="flex h-full flex-col items-center gap-4 overflow-auto py-4">
        {!doc && <div className="u-skel h-[60vh] w-[min(90%,560px)]" />}
        {doc && Array.from({ length: doc.numPages }, (_, i) => <canvas key={i} data-p={i + 1} className="u-page shrink-0 rounded-sm bg-white shadow-xl" />)}
      </div>
      {doc && (
        <div className="absolute bottom-3 left-1/2 flex -translate-x-1/2 items-center gap-1 rounded-full border border-border bg-surface px-1.5 py-1 shadow-xl" dir="ltr">
          <button type="button" aria-label={t("common.zoomOut")} onClick={() => setScale((s) => Math.max(0.5, +(s - 0.15).toFixed(2)))} className="u-press grid size-7 place-items-center rounded-full hover:bg-surface-2"><Minus className="size-4" /></button>
          <span className="tabular w-12 text-center text-[12px] font-medium">{Math.round(scale * 100)}%</span>
          <button type="button" aria-label={t("common.zoomIn")} onClick={() => setScale((s) => Math.min(3, +(s + 0.15).toFixed(2)))} className="u-press grid size-7 place-items-center rounded-full hover:bg-surface-2"><Plus className="size-4" /></button>
          <span className="mx-1 h-4 w-px bg-border" />
          <span className="tabular px-2 text-[12px] text-muted">{page} / {doc.numPages}</span>
        </div>
      )}
    </div>
  );
}
