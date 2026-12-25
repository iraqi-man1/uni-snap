import { useMemo, useRef, useState, type KeyboardEvent, type ReactNode } from "react";
import { ArrowDown, ArrowUp, Columns3 } from "lucide-react";
import { cn } from "@blueprint/shared/utils";
import { useT } from "@blueprint/shared/i18n";
import { openMenu } from "@blueprint/shared/services";
import { usePrefs } from "@blueprint/settings/prefs";
import { Checkbox } from "./toggles";
import { EmptyState } from "./empty";
import { Popover } from "./popover";

export interface Column<T> {
  id: string;
  label: string;
  /** Renders the cell. */
  cell: (row: T) => ReactNode;
  /** Value used for sorting. Omit to make the column not sortable. */
  sort?: (row: T) => string | number;
  /** Tailwind width class, for example "w-32". Default is flexible. */
  width?: string;
  /** Hidden by default; the user can show it from the column picker. */
  hiddenByDefault?: boolean;
  align?: "start" | "end";
}

export interface DataTableProps<T> {
  /** Unique id: the column choice is saved under it. */
  tableId: string;
  rows: T[];
  columns: Column<T>[];
  rowKey: (row: T) => string;
  /** Opens a row (double-click, Enter). */
  onOpen?: (row: T) => void;
  /** Menu for right-click on a row. */
  rowMenu?: (row: T) => { label: string; icon?: ReactNode; danger?: boolean; run: () => void }[];
  /** Selected row, highlighted. */
  selectedKey?: string | null;
  onSelect?: (row: T) => void;
  /** Shows checkboxes for multi-select. */
  selectable?: boolean;
  selectedKeys?: Set<string>;
  onToggleKey?: (key: string) => void;
  empty?: ReactNode;
  className?: string;
}

/**
 * Sortable table with a saved column picker, keyboard rows (↑ ↓ Enter), right-click menus and
 * optional multi-select. Column visibility is saved per table in the settings store.
 */
export function DataTable<T>({ tableId, rows, columns, rowKey, onOpen, rowMenu, selectedKey, onSelect, selectable, selectedKeys, onToggleKey, empty, className }: DataTableProps<T>) {
  const t = useT();
  const saved = usePrefs((s) => s.getCustom<string[] | null>(`table.${tableId}`, null));
  const setCustom = usePrefs((s) => s.setCustom);
  const visibleIds = saved ?? columns.filter((c) => !c.hiddenByDefault).map((c) => c.id);
  const cols = columns.filter((c) => visibleIds.includes(c.id));
  const [sort, setSort] = useState<{ id: string; dir: 1 | -1 } | null>(null);
  const [active, setActive] = useState(0);
  const [pickerOpen, setPickerOpen] = useState(false);
  const pickerBtn = useRef<HTMLButtonElement>(null);
  const body = useRef<HTMLDivElement>(null);

  const sorted = useMemo(() => {
    if (!sort) return rows;
    const col = columns.find((c) => c.id === sort.id);
    if (!col?.sort) return rows;
    return [...rows].sort((a, b) => {
      const x = col.sort!(a), y = col.sort!(b);
      return (x < y ? -1 : x > y ? 1 : 0) * sort.dir;
    });
  }, [rows, sort, columns]);

  const onKey = (e: KeyboardEvent) => {
    if (e.key === "ArrowDown") { e.preventDefault(); setActive((a) => Math.min(sorted.length - 1, a + 1)); }
    else if (e.key === "ArrowUp") { e.preventDefault(); setActive((a) => Math.max(0, a - 1)); }
    else if (e.key === "Enter" && sorted[active]) { e.preventDefault(); onOpen?.(sorted[active]); }
    if (sorted[active]) onSelect?.(sorted[active]);
  };

  const toggleCol = (id: string) => {
    const next = visibleIds.includes(id) ? visibleIds.filter((x) => x !== id) : [...visibleIds, id];
    setCustom(`table.${tableId}`, next);
  };

  if (!rows.length) return <>{empty ?? <EmptyState title={t("common.noResults")} />}</>;

  return (
    <div className={cn("relative", className)}>
      <div className="mb-2 flex justify-end">
        <button ref={pickerBtn} type="button" onClick={() => setPickerOpen((o) => !o)} className="u-press inline-flex items-center gap-1.5 rounded-md px-2 py-1 text-[12.5px] text-muted hover:bg-surface-2 hover:text-fg">
          <Columns3 className="size-3.5" />
          {t("table.columns")}
        </button>
        <Popover anchor={pickerBtn} open={pickerOpen} onClose={() => setPickerOpen(false)} width={220} className="p-2">
          {columns.map((c) => (
            <div key={c.id} className="px-1 py-1">
              <Checkbox checked={visibleIds.includes(c.id)} onChange={() => toggleCol(c.id)} label={c.label} />
            </div>
          ))}
        </Popover>
      </div>
      <div className="overflow-hidden rounded-lg border border-border bg-surface">
        <div className="flex border-b border-border bg-surface-2/60 text-[12px] font-semibold text-muted">
          {selectable && <div className="w-10 shrink-0" />}
          {cols.map((c) => (
            <button
              key={c.id}
              type="button"
              disabled={!c.sort}
              onClick={() => c.sort && setSort((s) => (s?.id === c.id ? { id: c.id, dir: s.dir === 1 ? -1 : 1 } : { id: c.id, dir: 1 }))}
              className={cn("flex items-center gap-1 px-3 py-2 text-start outline-none", c.width ?? "flex-1 min-w-0", c.sort && "hover:text-fg")}
            >
              <span className="truncate">{c.label}</span>
              {sort?.id === c.id && (sort.dir === 1 ? <ArrowUp className="size-3" /> : <ArrowDown className="size-3" />)}
            </button>
          ))}
        </div>
        <div ref={body} tabIndex={0} onKeyDown={onKey} className="outline-none">
          {sorted.map((row, i) => {
            const key = rowKey(row);
            const isSel = key === selectedKey;
            return (
              <div
                key={key}
                data-i={i}
                role="row"
                aria-selected={isSel || undefined}
                onClick={() => { setActive(i); onSelect?.(row); }}
                onDoubleClick={() => onOpen?.(row)}
                onContextMenu={rowMenu ? (e) => openMenu(e, rowMenu(row).map((m) => ({ label: m.label, icon: m.icon, danger: m.danger, run: m.run }))) : undefined}
                className={cn(
                  "flex cursor-default items-center border-b border-border/60 text-[13px] last:border-b-0 hover:bg-surface-2/70",
                  isSel && "bg-accent-soft/60",
                  i === active && "shadow-[inset_3px_0_0_var(--accent)]",
                )}
              >
                {selectable && (
                  <div className="flex w-10 shrink-0 justify-center">
                    <Checkbox checked={!!selectedKeys?.has(key)} onChange={() => onToggleKey?.(key)} aria-label={key} />
                  </div>
                )}
                {cols.map((c) => (
                  <div key={c.id} className={cn("truncate px-3 py-2", c.width ?? "flex-1 min-w-0", c.align === "end" && "text-end")}>{c.cell(row)}</div>
                ))}
              </div>
            );
          })}
        </div>
      </div>
    </div>
  );
}
