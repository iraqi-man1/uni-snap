/**
 * Command palette (Ctrl K) and the shortcut sheet (?). Both are generic: the app passes its own
 * commands and records. Search uses normalize(), so أ/ا, ة/ه, ى/ي, diacritics and Arabic digits match.
 */
import { useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { ArrowLeft, ArrowRight, Search } from "lucide-react";
import { cn } from "@blueprint/shared/utils";
import { normalize } from "@blueprint/shared/utils";
import { useT, registerMessages } from "@blueprint/shared/i18n";
import { useOverlay } from "@blueprint/shared/services";
import { usePrefs } from "@blueprint/settings/prefs";
import { Dialog } from "@blueprint/ui/dialog";

export interface Command {
  id: string;
  label: string;
  /** Extra words that match the search (for example a page's synonyms). */
  keywords?: string;
  /** Right-hand hint, such as a shortcut or a number. */
  hint?: string;
  icon?: ReactNode;
  /** Group heading in the list. */
  group?: string;
  run: () => void;
}

registerMessages("ar", { "sc.title": "اختصارات لوحة المفاتيح", "sc.general": "عام", "sc.palette": "بحث وأوامر", "sc.help": "عرض الاختصارات", "sc.zoomIn": "تكبير النص", "sc.zoomOut": "تصغير النص", "sc.zoomReset": "إعادة حجم النص", "sc.focus": "وضع التركيز", "sc.back": "رجوع", "sc.forward": "تقدم" });
registerMessages("en", { "sc.title": "Keyboard shortcuts", "sc.general": "General", "sc.palette": "Search and commands", "sc.help": "Show shortcuts", "sc.zoomIn": "Zoom in", "sc.zoomOut": "Zoom out", "sc.zoomReset": "Reset zoom", "sc.focus": "Focus mode", "sc.back": "Back", "sc.forward": "Forward" });

/** Ctrl K palette. Pass the app's commands (pages, actions, records). Filtering happens here. */
export function CommandPalette({ commands, placeholder, groupLabels, hint }: {
  commands: Command[];
  placeholder?: string;
  /** Map of group id to heading. Unknown groups show their id. */
  groupLabels?: Record<string, string>;
  /** Footer text, for example "↑↓ move · Enter open". */
  hint?: string;
}) {
  const open = useOverlay((s) => s.palette);
  const set = useOverlay((s) => s.set);
  const t = useT();
  const lang = usePrefs((s) => s.lang);
  const [q, setQ] = useState("");
  const [active, setActive] = useState(0);
  const listRef = useRef<HTMLDivElement>(null);
  useEffect(() => { if (open) { setQ(""); setActive(0); } }, [open]);
  const close = () => set({ palette: false });
  const Arrow = lang === "ar" ? ArrowLeft : ArrowRight;

  const rows = useMemo(() => {
    const n = normalize(q);
    return commands
      .filter((c) => !n || normalize(`${c.label} ${c.keywords ?? ""}`).includes(n))
      .slice(0, 60);
  }, [q, commands]);

  useEffect(() => {
    listRef.current?.querySelector<HTMLElement>(`[data-i="${active}"]`)?.scrollIntoView({ block: "nearest" });
  }, [active]);

  const runRow = (c: Command) => { close(); c.run(); };
  let lastGroup: string | undefined;

  return (
    <Dialog open={open} onClose={close} title={<span className="flex items-center gap-2"><Search className="size-4 text-muted" />{t("common.search")}</span>} className="mt-[12vh] self-start">
      <input
        autoFocus
        value={q}
        onChange={(e) => { setQ(e.target.value); setActive(0); }}
        onKeyDown={(e) => {
          if (e.key === "ArrowDown") { e.preventDefault(); setActive((a) => Math.min(rows.length - 1, a + 1)); }
          if (e.key === "ArrowUp") { e.preventDefault(); setActive((a) => Math.max(0, a - 1)); }
          if (e.key === "Enter" && rows[active]) { e.preventDefault(); runRow(rows[active]); }
        }}
        placeholder={placeholder ?? t("common.search")}
        className="mb-3 h-11 w-full rounded-lg border border-border-strong/80 bg-surface px-3.5 text-[14.5px] outline-none focus:border-accent focus:ring-2 focus:ring-ring/40"
      />
      <div ref={listRef} className="-mx-2 max-h-[50vh] overflow-y-auto">
        {rows.length === 0 && <div className="px-3 py-6 text-center text-[13px] text-muted">{t("common.noResults")}</div>}
        {rows.map((c, i) => {
          const head = c.group && c.group !== lastGroup ? (groupLabels?.[c.group] ?? c.group) : null;
          lastGroup = c.group;
          return (
            <div key={c.id}>
              {head && <div className="px-3 pt-2 pb-1 text-[11px] font-semibold tracking-wide text-muted">{head}</div>}
              <button
                type="button"
                data-i={i}
                onPointerMove={() => setActive(i)}
                onClick={() => runRow(c)}
                className={cn("flex w-full items-center gap-3 rounded-md px-3 py-2 text-start text-[13.5px] [&_svg]:size-4", i === active ? "bg-accent-soft text-accent-strong" : "text-fg")}
              >
                {c.icon && <span className={cn("shrink-0", i !== active && "text-muted")}>{c.icon}</span>}
                <span className="min-w-0 flex-1 truncate" dir="auto">{c.label}</span>
                {c.hint && <span className="tabular shrink-0 text-[11.5px] text-muted" dir="auto">{c.hint}</span>}
                {i === active && <Arrow className="shrink-0" />}
              </button>
            </div>
          );
        })}
      </div>
      {hint && <div className="mt-3 border-t border-border pt-2 text-center text-[11.5px] text-muted">{hint}</div>}
    </Dialog>
  );
}

export interface ShortcutGroup {
  title: string;
  rows: [keys: string[], label: string][];
}

/** The "?" sheet: every shortcut in one place. The app passes its own groups. */
export function ShortcutsPanel({ groups }: { groups: ShortcutGroup[] }) {
  const open = useOverlay((s) => s.shortcuts);
  const set = useOverlay((s) => s.set);
  const t = useT();
  return (
    <Dialog open={open} onClose={() => set({ shortcuts: false })} title={t("sc.title")} wide>
      <div className="grid gap-6 sm:grid-cols-2">
        {groups.map((g) => (
          <div key={g.title}>
            <h4 className="mb-2 text-[12px] font-semibold tracking-wide text-muted">{g.title}</h4>
            <div className="flex flex-col divide-y divide-border rounded-lg border border-border">
              {g.rows.map(([keys, label], i) => (
                <div key={i} className="flex items-center justify-between gap-3 px-3 py-2 text-[13px]">
                  <span>{label}</span>
                  <span className="flex gap-1" dir="ltr">{keys.map((k) => <kbd key={k}>{k}</kbd>)}</span>
                </div>
              ))}
            </div>
          </div>
        ))}
      </div>
    </Dialog>
  );
}
