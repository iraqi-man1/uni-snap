import { useMemo, useRef, useState, type KeyboardEvent } from "react";
import { X } from "lucide-react";
import { cn } from "@blueprint/shared/utils";
import { normalize } from "@blueprint/shared/utils";
import { useT } from "@blueprint/shared/i18n";
import { inputClass } from "./input";
import { Popover } from "./popover";

/** Free text with suggestions taken from earlier values. Custom list, not <datalist>. */
export function Combobox({ value, onChange, suggestions, placeholder, id, invalid }: {
  value: string; onChange: (v: string) => void; suggestions: string[]; placeholder?: string; id?: string; invalid?: boolean;
}) {
  const ref = useRef<HTMLInputElement>(null);
  const [open, setOpen] = useState(false);
  const [active, setActive] = useState(0);
  const shown = useMemo(() => {
    const q = normalize(value);
    return suggestions.filter((s) => s !== value && (!q || normalize(s).includes(q))).slice(0, 8);
  }, [suggestions, value]);

  const onKey = (e: KeyboardEvent) => {
    if (!open || !shown.length) return;
    if (e.key === "ArrowDown") { e.preventDefault(); setActive((a) => Math.min(shown.length - 1, a + 1)); }
    if (e.key === "ArrowUp") { e.preventDefault(); setActive((a) => Math.max(0, a - 1)); }
    if (e.key === "Enter") { e.preventDefault(); onChange(shown[active]); setOpen(false); }
  };

  return (
    <>
      <input
        id={id}
        ref={ref}
        value={value}
        autoComplete="off"
        spellCheck={false}
        aria-invalid={invalid || undefined}
        placeholder={placeholder}
        onFocus={() => setOpen(true)}
        onChange={(e) => { onChange(e.target.value); setOpen(true); setActive(0); }}
        onKeyDown={onKey}
        className={cn(inputClass, "h-9")}
      />
      <Popover anchor={ref} open={open && shown.length > 0} onClose={() => setOpen(false)} matchWidth className="p-1">
        {shown.map((s, i) => (
          <div
            key={s}
            onPointerEnter={() => setActive(i)}
            onMouseDown={(e) => e.preventDefault()}
            onClick={() => { onChange(s); setOpen(false); }}
            className={cn("cursor-pointer truncate rounded-md px-2.5 py-1.5 text-[13px]", i === active && "bg-surface-2")}
          >
            {s}
          </div>
        ))}
      </Popover>
    </>
  );
}

/** Tags: type and press Enter or comma; Backspace removes the last tag. Suggestions appear while typing. */
export function TagInput({ value, onChange, suggestions = [], placeholder }: {
  value: string[]; onChange: (v: string[]) => void; suggestions?: string[]; placeholder?: string;
}) {
  const t = useT();
  const ref = useRef<HTMLInputElement>(null);
  const box = useRef<HTMLDivElement>(null);
  const [q, setQ] = useState("");
  const [open, setOpen] = useState(false);
  const [active, setActive] = useState(0);
  const shown = useMemo(() => {
    const n = normalize(q);
    return n ? suggestions.filter((s) => !value.includes(s) && normalize(s).includes(n)).slice(0, 6) : [];
  }, [q, suggestions, value]);
  const add = (s: string) => {
    const v = s.trim();
    if (v && !value.includes(v)) onChange([...value, v]);
    setQ("");
  };
  return (
    <>
      <div
        ref={box}
        onClick={() => ref.current?.focus()}
        className={cn(inputClass, "flex min-h-9 cursor-text flex-wrap items-center gap-1.5 px-2 py-1.5 focus-within:border-accent focus-within:ring-2 focus-within:ring-ring/40")}
      >
        {value.map((tag) => (
          <span key={tag} className="u-pop inline-flex items-center gap-1 rounded-full border border-accent/20 bg-accent-soft py-0.5 ps-2 pe-1 text-[12px] font-medium text-accent-strong">
            {tag}
            <button type="button" aria-label={t("common.delete")} onClick={(e) => { e.stopPropagation(); onChange(value.filter((x) => x !== tag)); }} className="grid size-4 place-items-center rounded-full hover:bg-accent/15">
              <X className="size-3" />
            </button>
          </span>
        ))}
        <input
          ref={ref}
          value={q}
          spellCheck={false}
          onChange={(e) => { setQ(e.target.value); setOpen(true); setActive(0); }}
          onKeyDown={(e) => {
            if (e.key === "ArrowDown" && shown.length) { e.preventDefault(); setActive((a) => Math.min(shown.length - 1, a + 1)); }
            else if (e.key === "ArrowUp" && shown.length) { e.preventDefault(); setActive((a) => Math.max(0, a - 1)); }
            else if (e.key === "Enter" || e.key === "," || e.key === "،") { e.preventDefault(); add(open && shown[active] ? shown[active] : q); }
            else if (e.key === "Backspace" && !q && value.length) onChange(value.slice(0, -1));
          }}
          onBlur={() => q && add(q)}
          placeholder={value.length ? "" : placeholder}
          className="h-6 min-w-24 flex-1 bg-transparent text-sm outline-none placeholder:text-muted/70"
        />
      </div>
      <Popover anchor={box} open={open && shown.length > 0} onClose={() => setOpen(false)} matchWidth className="p-1">
        {shown.map((s, i) => (
          <div key={s} onPointerEnter={() => setActive(i)} onMouseDown={(e) => e.preventDefault()} onClick={() => add(s)} className={cn("cursor-pointer rounded-md px-2.5 py-1.5 text-[13px]", i === active && "bg-surface-2")}>
            {s}
          </div>
        ))}
      </Popover>
    </>
  );
}
