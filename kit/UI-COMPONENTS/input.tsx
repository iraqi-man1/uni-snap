import { forwardRef, type InputHTMLAttributes, type ReactNode, type TextareaHTMLAttributes } from "react";
import { cn } from "@blueprint/shared/utils";

export const inputClass =
  "w-full rounded-md border border-border-strong/80 bg-surface px-3 text-sm text-fg outline-none transition-[border-color,box-shadow] duration-150 placeholder:text-muted/70 focus:border-accent focus:ring-2 focus:ring-ring/40 aria-[invalid=true]:border-danger disabled:opacity-50";

/** Text input. `icon` sits at the start edge, `end` at the end edge (RTL-aware via logical properties). */
export const Input = forwardRef<HTMLInputElement, InputHTMLAttributes<HTMLInputElement> & { icon?: ReactNode; end?: ReactNode }>(
  ({ className, icon, end, ...props }, ref) => {
    if (!icon && !end) return <input ref={ref} spellCheck={false} className={cn(inputClass, "h-9", className)} {...props} />;
    return (
      <div className={cn("relative", className)}>
        {icon && <span className="pointer-events-none absolute inset-y-0 start-3 flex items-center text-muted [&_svg]:size-4">{icon}</span>}
        <input ref={ref} spellCheck={false} className={cn(inputClass, "h-9", icon && "ps-9", end && "pe-9")} {...props} />
        {end && <span className="absolute inset-y-0 end-1.5 flex items-center">{end}</span>}
      </div>
    );
  },
);
Input.displayName = "Input";

export const Textarea = forwardRef<HTMLTextAreaElement, TextareaHTMLAttributes<HTMLTextAreaElement>>(({ className, ...props }, ref) => (
  <textarea ref={ref} className={cn(inputClass, "min-h-20 resize-none py-2 leading-relaxed [field-sizing:content]", className)} {...props} />
));
Textarea.displayName = "Textarea";

/** A label, its control and a hint or error line. */
export function Field({ label, hint, error, children, className, htmlFor }: {
  label: ReactNode; hint?: ReactNode; error?: string | null; children: ReactNode; className?: string; htmlFor?: string;
}) {
  return (
    <div className={cn("flex flex-col gap-1.5", className)}>
      <label htmlFor={htmlFor} className="text-[13px] font-medium text-fg">{label}</label>
      {children}
      {error ? <p className="text-[12px] text-danger">{error}</p> : hint ? <p className="text-[12px] text-muted">{hint}</p> : null}
    </div>
  );
}
