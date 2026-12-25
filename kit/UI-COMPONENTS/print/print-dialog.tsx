import { useEffect, useMemo, useRef, useState } from "react";
import {
  ChevronDown, ChevronLeft, ChevronRight, Copy, Palette, Printer, RectangleHorizontal, RectangleVertical, RefreshCw, Wifi, WifiOff,
} from "lucide-react";
import { cn } from "@blueprint/shared/utils";
import { useT } from "@blueprint/shared/i18n";
import { toast } from "@blueprint/shared/services";
import { Dialog } from "../dialog";
import { Button } from "../button";
import { Select } from "../select";
import { Segmented, Switch } from "../toggles";
import { Row, Stepper } from "../stepper";
import "./messages";
import {
  PAPERS, defaultPrintSettings, marginsIn, parseRange, printerHasPaper, sheetCount, sheetIn,
  type PaperId, type PrintEngine, type PrintPage, type PrintSettings, type PrinterInfo,
} from "./types";

type Doc = { numPages: number; close(): void };

/** Thumbnails for the live preview (low resolution, cached per page). */
function useThumbs(blob: Blob | null, kind: "pdf" | "image", doc: Doc | null, engine: PrintEngine) {
  const [thumbs, setThumbs] = useState<Record<number, string>>({});
  const urls = useRef<string[]>([]);
  useEffect(() => () => { urls.current.forEach((u) => URL.revokeObjectURL(u)); urls.current = []; setThumbs({}); }, [blob]);
  const want = async (n: number) => {
    if (thumbs[n] || !blob) return;
    try {
      const p: PrintPage | null = kind === "pdf" ? (doc ? await engine.renderPage(doc, n, 48) : null) : await engine.imagePage(blob);
      if (!p) return;
      urls.current.push(p.url);
      setThumbs((t) => ({ ...t, [n]: p.url }));
    } catch { /* preview only */ }
  };
  return { thumbs, want };
}

/**
 * The print window: printer, copies, pages, layout, paper, duplex, and the advanced settings,
 * with a live preview of how the sheets will look. The engine sends the pages to the printer.
 */
export function PrintDialog({ open, onClose, blob, kind, name, engine, currentPage = 1 }: {
  open: boolean; onClose: () => void; blob: Blob | null; kind: "pdf" | "image"; name: string; engine: PrintEngine; currentPage?: number;
}) {
  const t = useT();
  const [s, setS] = useState<PrintSettings>(() => engine.loadSettings() ?? defaultPrintSettings());
  const set = <K extends keyof PrintSettings>(k: K, v: PrintSettings[K]) => setS((o) => ({ ...o, [k]: v }));
  const [printers, setPrinters] = useState<PrinterInfo[] | null>(null);
  const [loadingPrinters, setLoadingPrinters] = useState(false);
  const [doc, setDoc] = useState<Doc | null>(null);
  const [numPages, setNumPages] = useState(1);
  const [which, setWhich] = useState<"all" | "current" | "custom">("all");
  const [range, setRange] = useState("");
  const [more, setMore] = useState(false);
  const [sheetIdx, setSheetIdx] = useState(0);
  const [busy, setBusy] = useState<null | "prep" | "send">(null);

  // Printers
  const refresh = async () => {
    setLoadingPrinters(true);
    try {
      const list = await engine.listPrinters();
      setPrinters(list);
      setS((o) => (o.printer && list.some((p) => p.name === o.printer) ? o : { ...o, printer: list.find((p) => p.isDefault)?.name ?? list[0]?.name ?? null }));
    } catch (e) {
      setPrinters([]);
      toast.error(t("print.failed", { e: String(e) }));
    } finally {
      setLoadingPrinters(false);
    }
  };
  useEffect(() => { if (open) { void refresh(); setSheetIdx(0); } }, [open]); // eslint-disable-line react-hooks/exhaustive-deps

  // Document
  useEffect(() => {
    if (!open || !blob) return;
    let d: Doc | null = null;
    let dead = false;
    if (kind === "pdf") {
      engine.open(blob).then((x) => { d = x; if (!dead) { setDoc(x); setNumPages(x.numPages); } }).catch(() => {});
    } else setNumPages(1);
    return () => { dead = true; d?.close(); setDoc(null); };
    // eslint-disable-next-line react-hooks/exhaustive-deps -- the engine is created once per app
  }, [open, blob, kind]);

  const printer = printers?.find((p) => p.name === s.printer);
  const canColor = !printer || printer.color || !printers?.length;
  const canDuplex = !printer || printer.duplex || !printers?.length;
  const effective: PrintSettings = { ...s, color: canColor ? s.color : "mono", duplex: canDuplex ? s.duplex : "one" };

  const pages = useMemo(() => {
    if (which === "current") return [Math.min(Math.max(1, currentPage), numPages)];
    if (which === "custom") return parseRange(range, numPages);
    return Array.from({ length: numPages }, (_, i) => i + 1);
  }, [which, range, numPages, currentPage]);
  const rangeBad = which === "custom" && range.trim() !== "" && !pages;

  // Preview: sheets of `perSheet` pages each.
  const sheets = useMemo(() => {
    const list = pages ?? [];
    const out: number[][] = [];
    for (let i = 0; i < list.length; i += s.perSheet) out.push(list.slice(i, i + s.perSheet));
    return out.length ? out : [[]];
  }, [pages, s.perSheet]);
  const cur = sheets[Math.min(sheetIdx, sheets.length - 1)] ?? [];
  const { thumbs, want } = useThumbs(open ? blob : null, kind, doc, engine);
  useEffect(() => { cur.forEach((n) => want(n)); }, [cur.join(","), doc]); // eslint-disable-line react-hooks/exhaustive-deps
  useEffect(() => { setSheetIdx(0); }, [which, range, s.perSheet]);

  const sheet = sheetIn(s);
  const m = marginsIn(s);
  const grid = { 1: [1, 1], 2: [2, 1], 4: [2, 2], 6: [3, 2], 9: [3, 3], 16: [4, 4] }[s.perSheet];
  const [cols, rows] = sheet.w > sheet.h ? [Math.max(...grid), Math.min(...grid)] : [Math.min(...grid), Math.max(...grid)];

  const go = async () => {
    if (!blob || !pages) return;
    engine.saveSettings(s);
    setBusy("prep");
    const prepared: PrintPage[] = [];
    try {
      if (kind === "pdf") {
        const d = doc ?? (await engine.open(blob));
        try {
          for (const n of pages) prepared.push(await engine.renderPage(d, n, 200));
        } finally {
          if (d !== doc) d.close();
        }
      } else prepared.push(await engine.imagePage(blob));
      setBusy("send");
      await engine.print(prepared, effective);
      toast.success(t("print.sent", { p: s.printer ?? t("print.default") }));
      onClose();
    } catch (e) {
      const msg = String(e instanceof Error ? e.message : e);
      toast.error(engine.isPrinterUnavailable(e) ? t("print.unavailable") : t("print.failed", { e: msg }));
    } finally {
      prepared.forEach((p) => URL.revokeObjectURL(p.url));
      setBusy(null);
    }
  };

  const statusOf = (p: PrinterInfo) => (p.offline ? t("print.offline") : p.status === 4 ? t("print.busy") : t("print.ready"));
  const total = pages?.length ?? 0;

  return (
    <Dialog
      open={open}
      onClose={() => !busy && onClose()}
      wide
      className="w-[min(96vw,1020px)]"
      title={<span className="flex items-center gap-2"><Printer className="size-4 text-accent" />{t("print.title")} <span className="max-w-[420px] truncate text-[13px] font-normal text-muted" dir="auto">— {name}</span></span>}
      footer={
        <>
          <span className="me-auto text-[12.5px] text-muted tabular">
            {total > 0 && t("print.sheets", { s: sheetCount(total, effective), c: s.copies })}
          </span>
          <Button onClick={onClose} disabled={!!busy}>{t("common.cancel")}</Button>
          <Button variant="primary" onClick={go} loading={!!busy} disabled={!pages || !blob || (engine.available && printers !== null && !printers.length)} data-autofocus>
            {!busy && <Printer />}
            {busy === "prep" ? t("print.preparing") : busy === "send" ? t("print.sending") : t("print.go")}
          </Button>
        </>
      }
    >
      <div className="grid gap-5 md:h-[min(600px,64vh)] md:grid-cols-[340px_1fr]">
        {/* ── Settings (scrolls on its own; the preview stays in view) ── */}
        <div className="-mx-1 grid content-start gap-4 px-1 pb-1 md:overflow-y-auto">
          <Row label={t("print.printer")}>
            <div className="flex gap-2">
              <Select
                className="min-w-0 flex-1"
                aria-label={t("print.printer")}
                value={s.printer}
                onChange={(v) => v && set("printer", v)}
                placeholder={loadingPrinters ? t("print.loadingPrinters") : printers && !printers.length ? (engine.available ? t("print.noPrinters") : t("print.default")) : t("print.printer")}
                searchable={(printers?.length ?? 0) > 8}
                options={(printers ?? []).map((p) => ({
                  value: p.name,
                  label: p.name,
                  icon: p.offline ? <WifiOff className="text-danger" /> : p.network ? <Wifi /> : <Printer />,
                  hint: [p.isDefault ? t("print.default") : "", p.offline ? t("print.offline") : ""].filter(Boolean).join(" · ") || undefined,
                }))}
              />
              <Button size="icon" variant="secondary" aria-label={t("print.refresh")} title={t("print.refresh")} onClick={refresh} disabled={loadingPrinters}>
                <RefreshCw className={cn(loadingPrinters && "animate-spin")} />
              </Button>
            </div>
            {printer && (
              <div className="u-rise flex flex-wrap items-center gap-1.5 text-[11.5px] text-muted">
                <span className={cn("inline-flex items-center gap-1 rounded-full border px-2 py-0.5", printer.offline ? "border-danger/30 bg-danger-soft text-danger" : "border-success/25 bg-success-soft text-success")}>
                  <span className={cn("size-1.5 rounded-full", printer.offline ? "bg-danger" : "bg-success")} />
                  {statusOf(printer)}
                </span>
                {printer.color && <span className="inline-flex items-center gap-1 rounded-full border border-border bg-surface-2 px-2 py-0.5"><Palette className="size-3" />{t("print.colorOn")}</span>}
                {printer.duplex && <span className="inline-flex items-center gap-1 rounded-full border border-border bg-surface-2 px-2 py-0.5"><Copy className="size-3" />{t("print.duplex")}</span>}
                <span className="truncate" dir="auto" title={`${printer.driver} · ${printer.port}`}>{printer.driver}</span>
              </div>
            )}
          </Row>

          <div className="grid grid-cols-[auto_1fr] items-end gap-3">
            <Row label={t("print.copies")}>
              <Stepper value={s.copies} onChange={(v) => set("copies", v)} min={1} max={999} ariaLabel={t("print.copies")} />
            </Row>
            <div className={cn("pb-1.5 transition-opacity", s.copies < 2 && "pointer-events-none opacity-40")}>
              <Switch checked={s.collate} onChange={(v) => set("collate", v)} label={t("print.collate")} />
            </div>
          </div>

          <Row label={t("print.pages")}>
            <Segmented
              className="w-full"
              value={which}
              onChange={setWhich}
              options={[
                { value: "all", label: `${t("print.all")} (${numPages})` },
                { value: "current", label: t("print.current"), title: `${currentPage}` },
                { value: "custom", label: t("print.custom") },
              ]}
            />
            {which === "custom" && (
              <div className="u-rise">
                <input
                  autoFocus
                  dir="ltr"
                  value={range}
                  onChange={(e) => setRange(e.target.value)}
                  placeholder={t("print.rangeHint")}
                  aria-invalid={rangeBad}
                  className="tabular h-9 w-full rounded-md border border-border-strong/80 bg-surface px-3 text-[13.5px] outline-none transition-colors placeholder:text-muted/70 focus:border-accent focus:ring-2 focus:ring-ring/40 aria-[invalid=true]:border-danger"
                />
                <div className={cn("mt-1 text-[11.5px]", rangeBad ? "text-danger" : "text-muted")}>{rangeBad ? t("print.rangeBad", { n: numPages }) : t("print.rangeHint")}</div>
              </div>
            )}
          </Row>

          <div className="grid grid-cols-2 gap-3">
            <Row label={t("print.layout")}>
              <Segmented
                className="w-full"
                value={s.landscape ? "l" : "p"}
                onChange={(v) => set("landscape", v === "l")}
                options={[
                  { value: "p", label: "", icon: <RectangleVertical />, title: t("print.portrait") },
                  { value: "l", label: "", icon: <RectangleHorizontal />, title: t("print.landscape") },
                ]}
              />
            </Row>
            <Row label={t("print.color")}>
              <Segmented
                className={cn("w-full", !canColor && "pointer-events-none opacity-50")}
                value={effective.color}
                onChange={(v) => set("color", v)}
                options={[
                  { value: "color", label: "", icon: <span className="size-3.5 rounded-full bg-[conic-gradient(#e5484d,#f5a524,#46a758,#3e63dd,#8e4ec6,#e5484d)]" />, title: t("print.colorOn") },
                  { value: "mono", label: "", icon: <span className="size-3.5 rounded-full bg-[linear-gradient(90deg,#111_50%,#bbb_50%)]" />, title: t("print.mono") },
                ]}
              />
            </Row>
          </div>

          <Row label={t("print.paper")}>
            <Select<PaperId>
              aria-label={t("print.paper")}
              value={s.paper}
              onChange={(v) => v && set("paper", v)}
              options={(Object.keys(PAPERS) as PaperId[]).map((id) => ({
                value: id,
                label: id,
                hint: printerHasPaper(printer, id) ? `${PAPERS[id].mm} ${t("print.mm")}` : t("print.notOnPrinter"),
              }))}
            />
          </Row>

          <Row label={t("print.duplex")}>
            <Select<PrintSettings["duplex"]>
              aria-label={t("print.duplex")}
              disabled={!canDuplex}
              value={effective.duplex}
              onChange={(v) => v && set("duplex", v)}
              options={[
                { value: "one", label: t("print.oneSided") },
                { value: "long", label: t("print.longEdge") },
                { value: "short", label: t("print.shortEdge") },
              ]}
            />
          </Row>

          <div className="rounded-lg border border-border">
            <button type="button" onClick={() => setMore((v) => !v)} aria-expanded={more} className="u-press flex w-full items-center justify-between px-3 py-2.5 text-[13px] font-semibold">
              {t("print.more")}
              <ChevronDown className={cn("size-4 text-muted transition-transform duration-300 [transition-timing-function:var(--ease-out)]", more && "rotate-180")} />
            </button>
            {more && (
              <div className="u-rise grid gap-4 border-t border-border p-3">
                <Row label={t("print.perSheet")}>
                  <Segmented
                    size="sm"
                    className="w-full"
                    value={String(s.perSheet) as "1"}
                    onChange={(v) => set("perSheet", Number(v) as PrintSettings["perSheet"])}
                    options={["1", "2", "4", "6", "9", "16"].map((v) => ({ value: v as "1", label: v }))}
                  />
                </Row>
                <Row label={t("print.margins")}>
                  <Segmented
                    size="sm"
                    className="w-full"
                    value={s.margins}
                    onChange={(v) => set("margins", v)}
                    options={[
                      { value: "none", label: t("print.mNone") },
                      { value: "narrow", label: t("print.mNarrow") },
                      { value: "normal", label: t("print.mNormal") },
                      { value: "wide", label: t("print.mWide") },
                      { value: "custom", label: t("print.custom") },
                    ]}
                  />
                  {s.margins === "custom" && (
                    <div className="u-rise grid grid-cols-4 gap-1.5" dir="ltr">
                      {(["↑", "→", "↓", "←"] as const).map((a, i) => (
                        <label key={a} className="flex h-8 items-center gap-1 rounded-md border border-border-strong/80 bg-surface px-2 text-[12px] text-muted focus-within:border-accent">
                          <span>{a}</span>
                          <input
                            inputMode="numeric"
                            value={s.customMm[i]}
                            onChange={(e) => { const v = Math.min(60, Number(e.target.value.replace(/[^\d]/g, "")) || 0); const c = [...s.customMm] as PrintSettings["customMm"]; c[i] = v; set("customMm", c); }}
                            className="tabular w-full min-w-0 bg-transparent text-center text-[12.5px] font-semibold text-fg outline-none"
                          />
                        </label>
                      ))}
                    </div>
                  )}
                </Row>
                <Row label={t("print.scale")}>
                  <Segmented
                    size="sm"
                    className="w-full"
                    value={s.scaleMode}
                    onChange={(v) => set("scaleMode", v)}
                    options={[
                      { value: "fit", label: t("print.fit") },
                      { value: "actual", label: t("print.actual") },
                      { value: "custom", label: t("print.customScale") },
                    ]}
                  />
                  {s.scaleMode === "custom" && (
                    <div className="u-rise"><Stepper value={s.scalePct} onChange={(v) => set("scalePct", v)} min={10} max={200} step={5} suffix="%" ariaLabel={t("print.scale")} /></div>
                  )}
                </Row>
              </div>
            )}
          </div>
        </div>

        {/* ── Live preview ── */}
        <div className="relative flex min-h-[420px] flex-col items-center justify-center gap-4 overflow-hidden rounded-lg bg-canvas p-6">
          <div
            className={cn("relative bg-white shadow-[0_18px_40px_-12px_rgb(0_0_0/.35)] transition-[aspect-ratio,height,width] duration-300 [transition-timing-function:var(--ease-out)]", effective.color === "mono" && "grayscale")}
            style={{ aspectRatio: `${sheet.w} / ${sheet.h}`, height: sheet.w > sheet.h ? "auto" : "min(430px, 58vh)", width: sheet.w > sheet.h ? "min(100%, 560px)" : "auto" }}
          >
            {/* margin guides; ltr: the printer lays pages per sheet left to right, so the preview does too */}
            <div
              dir="ltr"
              className="absolute grid gap-[2%] border border-dashed border-accent/35"
              style={{
                top: `${(m[0] / sheet.h) * 100}%`, right: `${(m[1] / sheet.w) * 100}%`, bottom: `${(m[2] / sheet.h) * 100}%`, left: `${(m[3] / sheet.w) * 100}%`,
                gridTemplateColumns: `repeat(${cols}, 1fr)`, gridTemplateRows: `repeat(${rows}, 1fr)`,
              }}
            >
              {cur.map((n) => (
                <div key={n} className="flex min-h-0 min-w-0 items-center justify-center overflow-hidden">
                  {thumbs[n] ? (
                    <img
                      src={thumbs[n]}
                      alt=""
                      className="u-pop max-h-full max-w-full object-contain shadow-[0_0_0_1px_rgb(0_0_0/.12),0_2px_6px_rgb(0_0_0/.08)]"
                      style={s.scaleMode === "custom" ? { transform: `scale(${s.scalePct / 100})` } : undefined}
                    />
                  ) : (
                    <div className="u-skel size-full" />
                  )}
                </div>
              ))}
            </div>
            <span className="tabular absolute bottom-1.5 end-2 text-[10px] text-black/35" dir="ltr">{s.paper}</span>
          </div>
          <div className="flex items-center gap-1 rounded-full border border-border bg-surface px-1.5 py-1 shadow-sm" dir="ltr">
            <button type="button" aria-label="‹" disabled={sheetIdx <= 0} onClick={() => setSheetIdx((i) => i - 1)} className="u-press grid size-7 place-items-center rounded-full hover:bg-surface-2 disabled:opacity-30"><ChevronLeft className="size-4" /></button>
            <span className="tabular min-w-16 text-center text-[12px] font-medium">{Math.min(sheetIdx + 1, sheets.length)} / {sheets.length}</span>
            <button type="button" aria-label="›" disabled={sheetIdx >= sheets.length - 1} onClick={() => setSheetIdx((i) => i + 1)} className="u-press grid size-7 place-items-center rounded-full hover:bg-surface-2 disabled:opacity-30"><ChevronRight className="size-4" /></button>
          </div>
        </div>
      </div>
    </Dialog>
  );
}
