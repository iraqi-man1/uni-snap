/**
 * In-app updater state: checks GitHub Releases (through the Rust engine in the desktop app, or the
 * GitHub API in the browser), downloads the installer, verifies SHA-256 and starts it.
 * Configure the repository in app.config.ts: configureKit({ repo: "owner/name" }).
 */
import { create } from "zustand";
import { kit } from "@blueprint/shared/config";
import { invoke, isTauri } from "@blueprint/shared/native";
import { registerMessages } from "@blueprint/shared/i18n";
import { usePrefs } from "@blueprint/settings/prefs";
import { cmpVersion, notesOf } from "./version";

export { cmpVersion, notesOf };

export interface Release {
  version: string;
  name: string;
  notes: string;
  publishedAt: string;
  url: string;
  installer: { name: string; url: string; size: number } | null;
  sumsUrl: string | null;
}

export type UpdErr = "offline" | "rate" | "cert" | "dns" | "timeout" | "blocked" | "damaged" | "notfound" | "install" | "installCancelled" | "unknown";

registerMessages("ar", {
  "upd.title": "التحديثات",
  "upd.current": "الإصدار الحالي",
  "upd.latest": "أحدث إصدار",
  "upd.check": "تحقق الآن",
  "upd.checking": "جارٍ التحقق…",
  "upd.lastChecked": "آخر تحقق: {t}",
  "upd.never": "لم يتم التحقق بعد",
  "upd.upToDate": "أنت تستخدم أحدث إصدار.",
  "upd.available": "الإصدار {v} متوفر.",
  "upd.banner": "الإصدار {v} متوفر للتحميل.",
  "upd.view": "عرض",
  "upd.download": "تحميل التحديث",
  "upd.downloading": "جارٍ التحميل {p}%",
  "upd.verifying": "جارٍ التحقق من SHA-256…",
  "upd.install": "تثبيت وإعادة التشغيل",
  "upd.installing": "جارٍ بدء المثبّت…",
  "upd.notes": "ما الجديد",
  "upd.auto": "التحقق تلقائياً كل 6 ساعات",
  "upd.err.offline": "لا يوجد اتصال بالإنترنت.",
  "upd.err.rate": "تم تجاوز حد طلبات GitHub. حاول لاحقاً.",
  "upd.err.cert": "فشل التحقق من شهادة الأمان.",
  "upd.err.dns": "تعذر الوصول إلى GitHub.",
  "upd.err.timeout": "انتهت مهلة الاتصال.",
  "upd.err.blocked": "تم حظر الاتصال بـ GitHub (جدار حماية أو وكيل).",
  "upd.err.damaged": "الملف المحمّل تالف (SHA-256 غير مطابق). أعد التحميل.",
  "upd.err.notfound": "لم يُعثر على الإصدار.",
  "upd.err.install": "تعذر بدء المثبّت.",
  "upd.err.installCancelled": "أُلغي التثبيت.",
  "upd.err.unknown": "حدث خطأ غير متوقع.",
  "upd.openFolder": "فتح مجلد التحميلات",
  "upd.retry": "إعادة المحاولة",
});
registerMessages("en", {
  "upd.title": "Updates",
  "upd.current": "Current version",
  "upd.latest": "Latest version",
  "upd.check": "Check now",
  "upd.checking": "Checking…",
  "upd.lastChecked": "Last checked: {t}",
  "upd.never": "Not checked yet",
  "upd.upToDate": "You have the latest version.",
  "upd.available": "Version {v} is available.",
  "upd.banner": "Version {v} is ready to download.",
  "upd.view": "View",
  "upd.download": "Download update",
  "upd.downloading": "Downloading {p}%",
  "upd.verifying": "Verifying SHA-256…",
  "upd.install": "Install and restart",
  "upd.installing": "Starting installer…",
  "upd.notes": "What's new",
  "upd.auto": "Check automatically every 6 hours",
  "upd.err.offline": "No internet connection.",
  "upd.err.rate": "GitHub rate limit reached. Try later.",
  "upd.err.cert": "The security certificate could not be verified.",
  "upd.err.dns": "GitHub could not be reached.",
  "upd.err.timeout": "The connection timed out.",
  "upd.err.blocked": "Connection to GitHub is blocked (firewall or proxy).",
  "upd.err.damaged": "The download is damaged (SHA-256 mismatch). Download again.",
  "upd.err.notfound": "The release was not found.",
  "upd.err.install": "The installer could not be started.",
  "upd.err.installCancelled": "Installation was cancelled.",
  "upd.err.unknown": "An unexpected error occurred.",
  "upd.openFolder": "Open downloads folder",
  "upd.retry": "Try again",
});

interface UpdState {
  checking: boolean;
  releases: Release[];
  available: string | null;
  lastChecked: number | null;
  error: { code: UpdErr; detail: string } | null;
  download: { received: number; total: number; phase: "downloading" | "verifying" | "ready"; file?: string } | null;
  installing: boolean;
  check: (force?: boolean) => Promise<void>;
  downloadLatest: () => Promise<void>;
  install: () => Promise<void>;
}

/** Map an error text to one of the UpdErr codes (the panel shows a translated sentence for each). */
export function classify(e: unknown): { code: UpdErr; detail: string } {
  const detail = e instanceof Error ? e.message : String(e);
  const s = detail.toLowerCase();
  if (typeof navigator !== "undefined" && !navigator.onLine) return { code: "offline", detail };
  if (s.includes("rate limit") || s.includes("403")) return { code: "rate", detail };
  if (s.includes("certificate") || s.includes("ssl") || s.includes("tls")) return { code: "cert", detail };
  if (s.includes("dns") || s.includes("resolve") || s.includes("lookup")) return { code: "dns", detail };
  if (s.includes("timed out") || s.includes("timeout")) return { code: "timeout", detail };
  if (s.includes("refused") || s.includes("blocked") || s.includes("proxy")) return { code: "blocked", detail };
  if (s.includes("damaged") || s.includes("sha")) return { code: "damaged", detail };
  if (s.includes("404") || s.includes("not found")) return { code: "notfound", detail };
  if (s.includes("failed to fetch") || s.includes("network")) return { code: "offline", detail };
  return { code: "unknown", detail };
}

interface GhAsset { name: string; browser_download_url: string; size: number }
interface GhRelease { tag_name: string; name: string; body: string; published_at: string; html_url: string; draft: boolean; prerelease: boolean; assets: GhAsset[] }

/** Installer = the NSIS "x64-setup.exe" asset (or the first .exe). Checksums = SHA256SUMS.txt. */
export function fromGh(r: GhRelease): Release {
  const exe = r.assets.find((a) => /_x64-setup\.exe$/i.test(a.name)) ?? r.assets.find((a) => /\.exe$/i.test(a.name));
  const sums = r.assets.find((a) => a.name === "SHA256SUMS.txt");
  return {
    version: r.tag_name.replace(/^v/, ""),
    name: r.name || r.tag_name,
    notes: notesOf(r.body),
    publishedAt: r.published_at,
    url: r.html_url,
    installer: exe ? { name: exe.name, url: exe.browser_download_url, size: exe.size } : null,
    sumsUrl: sums?.browser_download_url ?? null,
  };
}

/** Browser fallback (npm run dev): the GitHub API allows CORS. The desktop app uses the Rust engine. */
async function fetchReleasesWeb(repo: string): Promise<Release[]> {
  const ctl = new AbortController();
  const tm = setTimeout(() => ctl.abort(new Error("timed out")), 15000);
  try {
    const h = { Accept: "application/vnd.github+json" };
    const [list, latest] = await Promise.all([
      fetch(`https://api.github.com/repos/${repo}/releases?per_page=30`, { headers: h, signal: ctl.signal }),
      fetch(`https://api.github.com/repos/${repo}/releases/latest`, { headers: h, signal: ctl.signal }),
    ]);
    if (list.status === 403) throw new Error("403 rate limit");
    if (!list.ok) throw new Error(`HTTP ${list.status}`);
    const arr = ((await list.json()) as GhRelease[]).filter((r) => !r.draft);
    if (latest.ok) {
      const l = (await latest.json()) as GhRelease;
      if (!arr.some((r) => r.tag_name === l.tag_name)) arr.unshift(l);
    }
    return arr.map(fromGh);
  } finally {
    clearTimeout(tm);
  }
}

const CACHE_MS = 10 * 60 * 1000;
let cache: { at: number; releases: Release[] } | null = null;
const key = (k: string) => kit.storagePrefix + k;

export const useUpdates = create<UpdState>((set, get) => ({
  checking: false,
  releases: [],
  available: (() => {
    const v = localStorage.getItem(key("updAvail"));
    return v && cmpVersion(v, kit.appVersion) > 0 ? v : null;
  })(),
  lastChecked: Number(localStorage.getItem(key("updChecked"))) || null,
  error: null,
  download: null,
  installing: false,

  check: async (force = false) => {
    if (get().checking || !kit.repo) return;
    set({ checking: true, error: null });
    try {
      let releases: Release[];
      if (!force && cache && Date.now() - cache.at < CACHE_MS) releases = cache.releases;
      else {
        releases = isTauri ? await invoke<Release[]>("check_updates", { repo: kit.repo }) : await fetchReleasesWeb(kit.repo);
        cache = { at: Date.now(), releases };
      }
      releases.sort((a, b) => cmpVersion(b.version, a.version));
      const newest = releases[0];
      const now = Date.now();
      localStorage.setItem(key("updChecked"), String(now));
      const available = newest && cmpVersion(newest.version, kit.appVersion) > 0 ? newest.version : null;
      localStorage.setItem(key("updAvail"), available ?? "");
      set({ releases, lastChecked: now, available });
    } catch (e) {
      set({ error: classify(e) });
    } finally {
      set({ checking: false });
    }
  },

  downloadLatest: async () => {
    const rel = get().releases[0];
    if (!rel?.installer || !isTauri) return;
    set({ download: { received: 0, total: rel.installer.size, phase: "downloading" }, error: null });
    const { listen } = await import("@tauri-apps/api/event");
    const un = await listen<{ received: number; total: number; phase: "downloading" | "verifying" }>("update-progress", (e) =>
      set({ download: { ...e.payload } }),
    );
    try {
      const file = await invoke<string>("download_update", { url: rel.installer.url, sumsUrl: rel.sumsUrl, fileName: rel.installer.name });
      set({ download: { received: rel.installer.size, total: rel.installer.size, phase: "ready", file } });
    } catch (e) {
      set({ download: null, error: classify(e) });
    } finally {
      un();
    }
  },

  install: async () => {
    const f = get().download?.file;
    if (!f || get().installing) return;
    set({ installing: true, error: null });
    try {
      // On success the app closes and the installer reopens it when done.
      await invoke("install_update", { fileName: f });
    } catch (e) {
      const detail = e instanceof Error ? e.message : String(e);
      const gone = detail.includes("installer not found");
      set({
        installing: false,
        download: gone ? null : get().download,
        error: { code: detail.includes("cancelled") ? "installCancelled" : gone ? "damaged" : "install", detail },
      });
    }
  },
}));

const SIX_HOURS = 6 * 60 * 60 * 1000;
/** Four seconds after start, at most once every six hours, unless the user turned it off. */
export function scheduleAutoCheck() {
  window.setTimeout(() => {
    if (!usePrefs.getState().autoUpdate || !kit.repo) return;
    const last = useUpdates.getState().lastChecked ?? 0;
    if (Date.now() - last < SIX_HOURS) return;
    useUpdates.getState().check();
  }, 4000);
}
