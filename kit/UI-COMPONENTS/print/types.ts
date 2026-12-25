// Print settings, paper sizes and the layout maths for the print dialog. Pure logic: no printer code.
// The app's engine (WebView2, CUPS, window.print...) is supplied through the PrintEngine interface.

export interface PrinterInfo {
  name: string;
  isDefault: boolean;
  offline: boolean;
  status: number;
  driver: string;
  port: string;
  network: boolean;
  color: boolean;
  duplex: boolean;
  papers: string[];
}

export type PaperId = "A4" | "A3" | "A5" | "B5" | "Letter" | "Legal";
/** Width × height in inches (portrait). */
export const PAPERS: Record<PaperId, { w: number; h: number; mm: string }> = {
  A4: { w: 8.27, h: 11.69, mm: "210 × 297" },
  A3: { w: 11.69, h: 16.54, mm: "297 × 420" },
  A5: { w: 5.83, h: 8.27, mm: "148 × 210" },
  B5: { w: 6.93, h: 9.84, mm: "176 × 250" },
  Letter: { w: 8.5, h: 11, mm: "216 × 279" },
  Legal: { w: 8.5, h: 14, mm: "216 × 356" },
};

export type MarginPreset = "none" | "narrow" | "normal" | "wide" | "custom";
export const MARGIN_IN: Record<Exclude<MarginPreset, "custom">, number> = { none: 0, narrow: 0.25, normal: 0.4, wide: 0.75 };

export interface PrintSettings {
  printer: string | null;
  copies: number;
  collate: boolean;
  color: "color" | "mono";
  duplex: "one" | "long" | "short";
  landscape: boolean;
  paper: PaperId;
  margins: MarginPreset;
  /** Custom margins in millimetres: top, right, bottom, left. */
  customMm: [number, number, number, number];
  scaleMode: "fit" | "actual" | "custom";
  scalePct: number;
  perSheet: 1 | 2 | 4 | 6 | 9 | 16;
}

export const defaultPrintSettings = (): PrintSettings => ({
  printer: null,
  copies: 1,
  collate: true,
  color: "color",
  duplex: "one",
  landscape: false,
  paper: "A4",
  margins: "normal",
  customMm: [10, 10, 10, 10],
  scaleMode: "fit",
  scalePct: 100,
  perSheet: 1,
});

/** A page ready to show or print: a blob URL and its size at 100 % in inches. */
export interface PrintPage {
  url: string;
  wIn: number;
  hIn: number;
}

/** What the dialog needs from the platform. Implement it once per app. */
export interface PrintEngine {
  /** True when a real printer list can be reached. False hides printer-specific messages. */
  available: boolean;
  listPrinters(): Promise<PrinterInfo[]>;
  loadSettings(): PrintSettings;
  saveSettings(s: PrintSettings): void;
  /** Opens a PDF for preview and page rendering. close() frees it. */
  open(blob: Blob): Promise<{ numPages: number; close(): void }>;
  renderPage(doc: { numPages: number }, n: number, dpi: number): Promise<PrintPage>;
  imagePage(blob: Blob): Promise<PrintPage>;
  /** Sends the prepared pages to the printer with the settings. */
  print(pages: PrintPage[], s: PrintSettings): Promise<void>;
  /** True when the error means the chosen printer is not reachable. */
  isPrinterUnavailable(e: unknown): boolean;
}

/** Does a printer's paper list (Windows names like "A4", "B5 (JIS)", "Letter") include this size? Empty list = unknown = yes. */
export function printerHasPaper(p: PrinterInfo | undefined, id: PaperId) {
  if (!p || !p.papers.length) return true;
  return p.papers.some((n) => n.trim().toLowerCase().startsWith(id.toLowerCase()));
}

/** Parse "1-3, 5, 8" (Arabic or Western digits, Arabic comma) into sorted unique pages, or null if invalid. */
export function parseRange(text: string, max: number): number[] | null {
  const norm = text
    .replace(/[٠-٩]/g, (d) => String("٠١٢٣٤٥٦٧٨٩".indexOf(d)))
    .replace(/[،؛;]/g, ",")
    .replace(/[–—]/g, "-")
    .trim();
  if (!norm) return null;
  const out = new Set<number>();
  for (const part of norm.split(",").map((s) => s.trim()).filter(Boolean)) {
    const m = /^(\d+)\s*(?:-\s*(\d+))?$/.exec(part);
    if (!m) return null;
    const a = Number(m[1]);
    const b = m[2] ? Number(m[2]) : a;
    if (a < 1 || b < 1 || a > max || b > max) return null;
    for (let i = Math.min(a, b); i <= Math.max(a, b); i++) out.add(i);
  }
  return out.size ? [...out].sort((x, y) => x - y) : null;
}

export function marginsIn(s: PrintSettings): [number, number, number, number] {
  if (s.margins === "custom") return s.customMm.map((mm) => Math.max(0, mm) / 25.4) as [number, number, number, number];
  const v = MARGIN_IN[s.margins];
  return [v, v, v, v];
}

/** Paper as printed: width × height in inches with the orientation applied. */
export function sheetIn(s: PrintSettings) {
  const p = PAPERS[s.paper];
  return s.landscape ? { w: p.h, h: p.w } : { w: p.w, h: p.h };
}

/** Number of physical sheets for the summary line. */
export function sheetCount(pages: number, s: PrintSettings) {
  const sides = Math.ceil(pages / s.perSheet);
  return s.duplex === "one" ? sides : Math.ceil(sides / 2);
}
