/**
 * Translations. Arabic and English are both required for every key.
 * The kit registers its own strings (common, jobs, window controls). Each app registers its own
 * dictionaries with registerMessages(). A missing key falls back to the key itself, so a typo is
 * visible in the UI rather than silent.
 */
import { usePrefs } from "@blueprint/settings/prefs";
import type { Lang } from "@blueprint/themes/theme";

export type TKey = string;
type Dict = Record<string, string>;

const messages: Record<Lang, Dict> = { ar: {}, en: {} };

export function registerMessages(lang: Lang, dict: Dict) {
  Object.assign(messages[lang], dict);
}

registerMessages("ar", {
  "common.back": "رجوع",
  "common.forward": "تقدم",
  "common.today": "اليوم",
  "common.delete": "حذف",
  "common.reset": "إعادة الحجم",
  "common.redo": "إعادة",
  "common.zoomIn": "تكبير",
  "common.zoomOut": "تصغير",
  "table.columns": "الأعمدة",
  "nav.hide": "إخفاء",
  "nav.arrange": "ترتيب الشريط",
  "nav.done": "تم",
  "nav.arrangeHint": "اضغط مطولاً على أي عنصر لترتيب الشريط أو إخفاء صفحات.",
  "nav.gotIt": "فهمت",
  "nav.updateAvailable": "يوجد تحديث",
  "nav.search": "بحث…",
  "common.close": "إغلاق",
  "common.cancel": "إلغاء",
  "common.search": "بحث",
  "common.choose": "اختر",
  "common.clear": "مسح",
  "common.open": "فتح",
  "common.noResults": "لا توجد نتائج",
  "job.left": "متبقي {t}",
  "job.cancel": "إلغاء",
  "win.close": "إغلاق النافذة",
  "win.minimize": "تصغير",
  "win.maximize": "تكبير",
  "win.restore": "استعادة",
  "nav.exitFocus": "خروج (Esc)",
  "nav.themeLight": "الوضع الفاتح",
  "nav.themeDark": "الوضع الداكن",
});

registerMessages("en", {
  "common.back": "Back",
  "common.forward": "Forward",
  "common.today": "Today",
  "common.delete": "Delete",
  "common.reset": "Reset size",
  "common.redo": "Redo",
  "common.zoomIn": "Zoom in",
  "common.zoomOut": "Zoom out",
  "table.columns": "Columns",
  "nav.hide": "Hide",
  "nav.arrange": "Arrange the bar",
  "nav.done": "Done",
  "nav.arrangeHint": "Long-press any item to rearrange the bar or hide pages.",
  "nav.gotIt": "Got it",
  "nav.updateAvailable": "Update available",
  "nav.search": "Search…",
  "common.close": "Close",
  "common.cancel": "Cancel",
  "common.search": "Search",
  "common.choose": "Choose",
  "common.clear": "Clear",
  "common.open": "Open",
  "common.noResults": "No results",
  "job.left": "{t} left",
  "job.cancel": "Cancel",
  "win.close": "Close window",
  "win.minimize": "Minimize",
  "win.maximize": "Maximize",
  "win.restore": "Restore",
  "nav.exitFocus": "Exit (Esc)",
  "nav.themeLight": "Light mode",
  "nav.themeDark": "Dark mode",
});

export function translate(lang: Lang, key: TKey, vars?: Record<string, string | number>) {
  let s = messages[lang][key] ?? key;
  if (vars) for (const [k, v] of Object.entries(vars)) s = s.replaceAll(`{${k}}`, String(v));
  return s;
}

/** Hook: re-renders when the language changes. */
export function useT() {
  const lang = usePrefs((s) => s.lang);
  return (key: TKey, vars?: Record<string, string | number>) => translate(lang, key, vars);
}

/** Non-hook access, for services and event handlers. */
export function t(key: TKey, vars?: Record<string, string | number>) {
  return translate(usePrefs.getState().lang, key, vars);
}

/** Dates: Western digits in data, month names in the UI language. */
export function fmtDate(iso: string | number, lang: Lang, opts: Intl.DateTimeFormatOptions = { year: "numeric", month: "short", day: "numeric" }) {
  const d = typeof iso === "number" ? new Date(iso) : new Date(iso + "T00:00:00");
  return new Intl.DateTimeFormat(lang === "ar" ? "ar-u-nu-latn" : "en-GB", opts).format(d);
}

export function fmtNum(n: number) {
  return new Intl.NumberFormat("en-US").format(n);
}
