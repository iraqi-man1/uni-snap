import { useCallback, useEffect, useRef, useState, type ReactNode } from "react";
import { ArrowLeft, ArrowRight, Copy, Layers, RefreshCw, RotateCw, ScanLine, ScanText, Square, StopCircle, Trash2 } from "lucide-react";
import { cn } from "@blueprint/shared/utils";
import { useT, registerMessages } from "@blueprint/shared/i18n";
import { confirmDialog, toast } from "@blueprint/shared/services";
import { Dialog } from "../dialog";
import { Button } from "../button";
import { Select } from "../select";
import { Segmented, Slider, Switch } from "../toggles";
import { Row } from "../stepper";
import "./messages";
import {
  SCAN_DPI, defaultScanSettings, type ScanColor, type ScanEngine, type ScanPaper, type ScanSettings,
  type ScanSource, type ScannedPage, type ScannerInfo,
} from "./types";

registerMessages("ar", { "scan.defaultName": "مسح ضوئي" });
registerMessages("en", { "scan.defaultName": "Scan" });

const stamp = () => {
  const d = new Date();
  const p = (n: number) => String(n).padStart(2, "0");
  return `${d.getFullYear()}-${p(d.getMonth() + 1)}-${p(d.getDate())} ${p(d.getHours())}.${p(d.getMinutes())}`;
};

/**
 * The scan window: pick the scanner and settings, scan one or many pages, review them (order,
 * rotate, delete), then save one PDF. The engine does the real work, so this UI is the same everywhere.
 */
export function ScanDialog({ open, onClose, onSave, engine }: {
  open: boolean;
  onClose: () => void;
  /** Receives the finished PDF. Resolve when it is stored. */
  onSave: (file: File, opts: { ocr: boolean }) => Promise<void>;
  engine: ScanEngine;
}) {
  const t = useT();
  const [s, setS] = useState<ScanSettings>(() => engine.loadSettings() ?? defaultScanSettings());
  const [scanners, setScanners] = useState<ScannerInfo[] | null>(null);
  const [loading, setLoading] = useState(false);
  const [pages, setPages] = useState<ScannedPage[]>([]);
  const [scanning, setScanning] = useState(false);
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [name, setName] = useState("");
  const pagesRef = useRef(pages);
  pagesRef.current = pages;

  const set = <K extends keyof ScanSettings>(k: K, v: ScanSettings[K]) =>
    setS((o) => {
      const n = { ...o, [k]: v };
      engine.saveSettings(n);
      return n;
    });

  const refresh = useCallback(async () => {
    setLoading(true);
    try {
      const list = await engine.listScanners();
      setScanners(list);
      setS((o) => {
        const dev = list.find((x) => x.id === o.device) ?? list[0];
        if (!dev) return o;
        const src: ScanSource = (o.source === "flatbed" && dev.flatbed) || (o.source === "feeder" && dev.feeder) || (o.source === "duplex" && dev.duplex) ? o.source : dev.flatbed ? "flatbed" : "feeder";
        return { ...o, device: dev.id, source: src };
      });
    } catch {
      setScanners([]);
    } finally {
      setLoading(false);
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps -- the engine is created once per app
  }, []);

  useEffect(() => {
    if (!open) return;
    setPages([]);
    setError(null);
    setName(`${t("scan.defaultName")} ${stamp()}`);
    void refresh();
    // eslint-disable-next-line react-hooks/exhaustive-deps -- open only; t changes identity every render
  }, [open, refresh]);

  // Free the page images when the window closes.
  useEffect(() => {
    if (open) return;
    for (const p of pagesRef.current) URL.revokeObjectURL(p.url);
  }, [open]);

  const scanner = scanners?.find((x) => x.id === s.device);

  const start = async () => {
    if (!s.device || scanning) return;
    setError(null);
    setScanning(true);
    try {
      await engine.scan(s, (blob) =>
        setPages((ps) => [...ps, { id: crypto.randomUUID(), blob, url: URL.createObjectURL(blob), rotation: 0 }]),
      );
    } catch (e) {
      setError(engine.errorMessage(e));
    } finally {
      setScanning(false);
    }
  };

  const stop = () => void engine.cancel();

  const close = async () => {
    if (saving) return;
    if (scanning) await engine.cancel();
    if (pages.length) {
      const ok = await confirmDialog({ title: t("scan.discard"), body: t("scan.discardBody", { n: pages.length }), confirmLabel: t("scan.discardYes"), danger: true });
      if (!ok) return;
    }
    onClose();
  };

  const save = async () => {
    if (!pages.length) return;
    setSaving(true);
    try {
      const pdf = await engine.toPdf(pages, s.dpi);
      const base = (name.trim() || `${t("scan.defaultName")} ${stamp()}`).replace(/\.pdf$/i, "");
      await onSave(new File([pdf], `${base}.pdf`, { type: "application/pdf" }), { ocr: s.ocr });
      toast.success(t("scan.saved"));
      for (const p of pages) URL.revokeObjectURL(p.url);
      setPages([]);
      onClose();
    } catch (e) {
      toast.error(String(e));
    } finally {
      setSaving(false);
    }
  };

  const move = (i: number, d: -1 | 1) =>
    setPages((ps) => {
      const j = i + d;
      if (j < 0 || j >= ps.length) return ps;
      const n = [...ps];
      [n[i], n[j]] = [n[j], n[i]];
      return n;
    });
  const rotate = (id: string) => setPages((ps) => ps.map((p) => (p.id === id ? { ...p, rotation: ((p.rotation + 90) % 360) as ScannedPage["rotation"] } : p)));
  const remove = (id: string) =>
    setPages((ps) => {
      const p = ps.find((x) => x.id === id);
      if (p) URL.revokeObjectURL(p.url);
      return ps.filter((x) => x.id !== id);
    });

  const sources: { value: ScanSource; label: string; icon: ReactNode }[] = [
    ...(!scanner || scanner.flatbed ? [{ value: "flatbed" as const, label: t("scan.flatbed"), icon: <Square /> }] : []),
    ...(scanner?.feeder ? [{ value: "feeder" as const, label: t("scan.feeder"), icon: <Layers /> }] : []),
    ...(scanner?.duplex ? [{ value: "duplex" as const, label: t("scan.duplex"), icon: <Copy /> }] : []),
  ];
  const none = scanners !== null && !scanners.length;
  const busy = scanning || saving;
  const rtl = typeof document !== "undefined" && document.documentElement.dir === "rtl";

  return (
    <Dialog
      open={open}
      onClose={close}
      wide
      className="w-[min(96vw,1080px)]"
      title={<span className="flex items-center gap-2"><ScanLine className="size-4 text-accent" />{t("scan.title")}</span>}
      footer={
        <>
          <span className="tabular me-auto text-[12.5px] text-muted">{pages.length > 0 && t("scan.pages", { n: pages.length })}</span>
          <Button onClick={close} disabled={saving}>{t("common.cancel")}</Button>
          {scanning ? (
            <Button variant="danger" onClick={stop}><StopCircle />{t("scan.cancel")}</Button>
          ) : (
            <Button variant={pages.length ? "secondary" : "primary"} onClick={start} disabled={!s.device || saving} data-autofocus={!pages.length || undefined}>
              <ScanLine />{pages.length ? t("scan.more") : t("scan.start")}
            </Button>
          )}
          {pages.length > 0 && (
            <Button variant="primary" onClick={save} loading={saving} disabled={scanning}>
              {saving ? t("scan.saving") : t("scan.save", { n: pages.length })}
            </Button>
          )}
        </>
      }
    >
      <div className="grid gap-5 md:h-[min(620px,66vh)] md:grid-cols-[320px_1fr]">
        {/* ── Settings ── */}
        <div className={cn("-mx-1 grid content-start gap-4 px-1 pb-1 md:overflow-y-auto", busy && "pointer-events-none opacity-60")}>
          <Row label={t("scan.scanner")}>
            <div className="flex gap-2">
              <Select
                className="min-w-0 flex-1"
                aria-label={t("scan.scanner")}
                value={s.device}
                onChange={(v) => v && set("device", v)}
                placeholder={loading ? t("scan.looking") : none ? t("scan.none") : t("scan.scanner")}
                options={(scanners ?? []).map((x) => ({ value: x.id, label: x.name || x.id, icon: <ScanLine />, hint: x.maker || undefined }))}
              />
              <Button size="icon" variant="secondary" aria-label={t("scan.refresh")} title={t("scan.refresh")} onClick={refresh} disabled={loading}>
                <RefreshCw className={cn(loading && "animate-spin")} />
              </Button>
            </div>
            {scanner && (
              <div className="u-rise flex flex-wrap gap-1.5 text-[11.5px] text-muted">
                <span className="inline-flex items-center gap-1 rounded-full border border-success/25 bg-success-soft px-2 py-0.5 text-success"><span className="size-1.5 rounded-full bg-success" />{t("print.ready")}</span>
                {scanner.flatbed && <span className="inline-flex items-center gap-1 rounded-full border border-border bg-surface-2 px-2 py-0.5"><Square className="size-3" />{t("scan.flatbed")}</span>}
                {scanner.feeder && <span className="inline-flex items-center gap-1 rounded-full border border-border bg-surface-2 px-2 py-0.5"><Layers className="size-3" />{t("scan.feeder")}</span>}
                {scanner.duplex && <span className="inline-flex items-center gap-1 rounded-full border border-border bg-surface-2 px-2 py-0.5"><Copy className="size-3" />{t("scan.duplex")}</span>}
              </div>
            )}
          </Row>

          {sources.length > 1 && (
            <Row label={t("scan.source")}>
              <Segmented className="w-full" value={s.source} onChange={(v) => set("source", v)} options={sources} />
            </Row>
          )}

          <Row label={t("scan.color")}>
            <Segmented<ScanColor>
              className="w-full"
              value={s.color}
              onChange={(v) => set("color", v)}
              options={[
                { value: "color", label: t("scan.colorFull"), icon: <span className="size-3.5 rounded-full bg-[conic-gradient(#e5484d,#f5a524,#46a758,#3e63dd,#8e4ec6,#e5484d)]" /> },
                { value: "gray", label: t("scan.gray"), icon: <span className="size-3.5 rounded-full bg-[linear-gradient(90deg,#333,#ccc)]" /> },
                { value: "bw", label: t("scan.bw"), icon: <span className="size-3.5 rounded-full bg-[linear-gradient(90deg,#111_50%,#fff_50%)] ring-1 ring-border-strong" /> },
              ]}
            />
          </Row>

          <Row label={t("scan.dpi")}>
            <Segmented
              className="w-full"
              value={String(s.dpi)}
              onChange={(v) => set("dpi", Number(v))}
              options={SCAN_DPI.map((d) => ({ value: String(d), label: String(d), title: t("scan.dpiHint", { n: d }) }))}
            />
          </Row>

          <Row label={t("scan.paper")}>
            <Select<ScanPaper>
              aria-label={t("scan.paper")}
              value={s.paper}
              onChange={(v) => v && set("paper", v)}
              options={[
                { value: "full", label: t("scan.paperFull") },
                ...Object.entries(engine.papers).map(([id, p]) => ({ value: id, label: id, hint: `${p.mm} ${t("print.mm")}` })),
              ]}
            />
          </Row>

          <div className="grid grid-cols-2 gap-4">
            <Row label={`${t("scan.brightness")} · ${s.brightness > 0 ? "+" : ""}${s.brightness}`}>
              <Slider centered min={-100} max={100} step={5} value={s.brightness} onChange={(v) => set("brightness", v)} aria-label={t("scan.brightness")} />
            </Row>
            <Row label={`${t("scan.contrast")} · ${s.contrast > 0 ? "+" : ""}${s.contrast}`}>
              <Slider centered min={-100} max={100} step={5} value={s.contrast} onChange={(v) => set("contrast", v)} aria-label={t("scan.contrast")} />
            </Row>
          </div>

          <Row label={t("scan.name")}>
            <input
              dir="auto"
              value={name}
              onChange={(e) => setName(e.target.value)}
              className="h-9 w-full rounded-md border border-border-strong/80 bg-surface px-3 text-[13.5px] outline-none transition-colors focus:border-accent focus:ring-2 focus:ring-ring/40"
            />
          </Row>

          <div className="rounded-lg border border-border bg-surface-2/50 px-3 py-2.5">
            <Switch checked={s.ocr} onChange={(v) => set("ocr", v)} label={<span className="flex items-center gap-2 text-[13px]"><ScanText className="size-4 text-accent" />{t("scan.ocr")}</span>} />
          </div>
        </div>

        {/* ── Pages ── */}
        <div className="relative min-h-[320px] overflow-y-auto rounded-xl border border-border bg-canvas p-4">
          {none && !pages.length ? (
            <div className="u-rise flex h-full flex-col items-center justify-center gap-3 text-center">
              <span className="grid size-16 place-items-center rounded-2xl bg-surface-2 text-muted"><ScanLine className="size-8" /></span>
              <div className="text-[15px] font-semibold">{engine.available ? t("scan.none") : t("scan.desktopOnly")}</div>
              {engine.available && <p className="max-w-sm text-[12.5px] text-muted">{t("scan.noneHint")}</p>}
              {engine.available && <Button onClick={refresh} loading={loading}><RefreshCw />{t("scan.refresh")}</Button>}
            </div>
          ) : !pages.length && !scanning ? (
            <div className="u-rise flex h-full flex-col items-center justify-center gap-3 text-center">
              <ScanIllustration />
              <div className="text-[15px] font-semibold">{t("scan.empty")}</div>
              <p className="max-w-sm text-[12.5px] text-muted">{t("scan.emptyHint")}</p>
            </div>
          ) : (
            <ol className="grid grid-cols-[repeat(auto-fill,minmax(150px,1fr))] gap-4">
              {pages.map((p, i) => (
                <li key={p.id} className="u-pop group relative">
                  <div className="relative grid aspect-[1/1.3] place-items-center overflow-hidden rounded-lg bg-surface shadow-[0_1px_3px_rgb(16_24_40/.12),0_0_0_1px_var(--border)]">
                    <img
                      src={p.url}
                      alt=""
                      className="max-h-full max-w-full object-contain transition-transform duration-300 [transition-timing-function:var(--ease-out)]"
                      style={{ transform: `rotate(${p.rotation}deg) scale(${p.rotation % 180 ? 0.77 : 1})` }}
                    />
                    <div className="absolute inset-x-1.5 bottom-1.5 flex justify-center gap-1 opacity-0 transition-opacity group-focus-within:opacity-100 group-hover:opacity-100">
                      <PageBtn label={t("scan.earlier")} onClick={() => move(i, -1)} disabled={i === 0}>{rtl ? <ArrowRight /> : <ArrowLeft />}</PageBtn>
                      <PageBtn label={t("scan.rotate")} onClick={() => rotate(p.id)}><RotateCw /></PageBtn>
                      <PageBtn label={t("scan.remove")} onClick={() => remove(p.id)} danger><Trash2 /></PageBtn>
                      <PageBtn label={t("scan.later")} onClick={() => move(i, 1)} disabled={i === pages.length - 1}>{rtl ? <ArrowLeft /> : <ArrowRight />}</PageBtn>
                    </div>
                  </div>
                  <div className="tabular mt-1.5 text-center text-[11.5px] text-muted">{t("ocr.page", { n: i + 1 })}</div>
                </li>
              ))}
              {scanning && (
                <li className="u-pop">
                  <div className="relative grid aspect-[1/1.3] place-items-center overflow-hidden rounded-lg bg-surface shadow-[0_0_0_1px_var(--border)]">
                    <div className="u-scanbar absolute inset-x-0 h-10" />
                    <ScanLine className="size-7 text-accent" />
                  </div>
                  <div className="mt-1.5 text-center text-[11.5px] text-accent">{t("scan.scanningPage", { n: pages.length + 1 })}</div>
                </li>
              )}
            </ol>
          )}
          {error && (
            <div role="alert" className="u-rise sticky bottom-0 mt-4 flex items-center gap-2 rounded-lg border border-danger/30 bg-danger-soft px-3 py-2 text-[12.5px] text-danger">
              <StopCircle className="size-4 shrink-0" />{error}
            </div>
          )}
        </div>
      </div>
    </Dialog>
  );
}

function PageBtn({ label, onClick, disabled, danger, children }: { label: string; onClick: () => void; disabled?: boolean; danger?: boolean; children: ReactNode }) {
  return (
    <button
      type="button"
      aria-label={label}
      title={label}
      onClick={onClick}
      disabled={disabled}
      className={cn(
        "u-press grid size-7 place-items-center rounded-md bg-surface/95 text-muted shadow-[0_1px_3px_rgb(16_24_40/.2),0_0_0_1px_var(--border)] backdrop-blur transition-colors disabled:opacity-35 [&_svg]:size-3.5",
        danger ? "hover:text-danger" : "hover:text-fg",
      )}
    >
      {children}
    </button>
  );
}

/** A sheet sliding under a scan light. */
export function ScanIllustration() {
  return (
    <svg viewBox="0 0 120 96" className="h-24 w-28" aria-hidden="true">
      <rect x="10" y="58" width="100" height="26" rx="6" fill="var(--surface-2)" stroke="var(--border-strong)" />
      <rect x="18" y="64" width="84" height="4" rx="2" fill="var(--accent)" opacity=".85" />
      <g className="u-sheet">
        <rect x="32" y="8" width="56" height="62" rx="4" fill="var(--surface)" stroke="var(--border-strong)" />
        <rect x="40" y="18" width="40" height="3" rx="1.5" fill="var(--border-strong)" />
        <rect x="40" y="26" width="32" height="3" rx="1.5" fill="var(--border)" />
        <rect x="40" y="34" width="36" height="3" rx="1.5" fill="var(--border)" />
        <rect x="40" y="42" width="24" height="3" rx="1.5" fill="var(--border)" />
      </g>
    </svg>
  );
}
