// Types and defaults for the scan dialog. The engine (WIA, SANE, a web API...) is supplied by the app
// through the ScanEngine interface, so the kit has no scanner code of its own.

export interface ScannerInfo {
  id: string;
  name: string;
  maker: string;
  flatbed: boolean;
  feeder: boolean;
  duplex: boolean;
}

export type ScanSource = "flatbed" | "feeder" | "duplex";
export type ScanColor = "color" | "gray" | "bw";
/** A paper id from the app's paper list, or "full" for the whole glass. */
export type ScanPaper = string;

export interface ScanSettings {
  device: string | null;
  source: ScanSource;
  color: ScanColor;
  dpi: number;
  paper: ScanPaper;
  brightness: number;
  contrast: number;
  ocr: boolean;
}

export const SCAN_DPI = [150, 200, 300, 600] as const;

export const defaultScanSettings = (): ScanSettings => ({
  device: null,
  source: "flatbed",
  color: "gray",
  dpi: 300,
  paper: "A4",
  brightness: 0,
  contrast: 0,
  ocr: true,
});

export interface ScannedPage {
  id: string;
  blob: Blob;
  url: string;
  /** Clockwise quarter turns. */
  rotation: 0 | 90 | 180 | 270;
}

/** What the dialog needs from the platform. Implement it once per app (see EXAMPLES/demo-app). */
export interface ScanEngine {
  /** True when a real scanner can be reached (desktop). False shows the "desktop only" message. */
  available: boolean;
  /** Paper sizes offered in the paper list, with their size in mm for the hint. */
  papers: Record<string, { mm: string }>;
  loadSettings(): ScanSettings;
  saveSettings(s: ScanSettings): void;
  listScanners(): Promise<ScannerInfo[]>;
  /** Scans one or many pages, calling onPage for each. Resolves with the page count. */
  scan(s: ScanSettings, onPage: (blob: Blob) => void): Promise<number>;
  cancel(): Promise<void>;
  /** Turns the reviewed pages (with rotation) into one PDF. dpi sets the physical page size. */
  toPdf(pages: ScannedPage[], dpi: number): Promise<Blob>;
  /** Translates an engine error into a message, or returns null when it is not an error. */
  errorMessage(e: unknown): string | null;
}
