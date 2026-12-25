import { Check } from "lucide-react";
import { cn } from "@blueprint/shared/utils";

/** Row of round colour choices (radio group). Pass the palette the app uses for the choice. */
export function Swatches({ value, onChange, colors }: { value: string; onChange: (c: string) => void; colors: string[] }) {
  return (
    <div role="radiogroup" className="flex flex-wrap gap-2">
      {colors.map((c) => (
        <button
          key={c}
          type="button"
          role="radio"
          aria-checked={c === value}
          aria-label={c}
          onClick={() => onChange(c)}
          className={cn("u-press grid size-7 place-items-center rounded-full outline-none ring-offset-2 ring-offset-surface focus-visible:ring-2 focus-visible:ring-ring", c === value && "ring-2 ring-[var(--c)]")}
          style={{ background: c, ["--c" as string]: c }}
        >
          {c === value && <Check className="u-pop size-3.5 text-white" strokeWidth={3} />}
        </button>
      ))}
    </div>
  );
}
