import { forwardRef, type ComponentType } from "react";
import { Copy, MousePointer2, MoveUpRight, Redo2, Save, Undo2, X } from "lucide-react";
import { Button } from "@blueprint/ui/button";
import { Swatches } from "@blueprint/ui/swatches";
import { useT } from "@blueprint/shared/i18n";
import { COLORS, SIZES, useEditor, type Tool } from "../annotate/editor";
import type { CaptureAction } from "../lib/keys";

const TOOLS: [Tool, ComponentType][] = [["select", MousePointer2], ["arrow", MoveUpRight]];
const DOT = { s: 5, m: 9, l: 14 };

const Line = () => <span className="mx-1 h-6 w-px bg-border" />;

export const Toolbar = forwardRef<HTMLDivElement, { busy: boolean; onAction: (a: CaptureAction) => void }>(({ busy, onAction }, ref) => {
  const t = useT();
  const { tool, color, size, history, setTool, setColor, setSize } = useEditor();

  const button = (key: string, label: string, Icon: ComponentType, on: () => void, o: { primary?: boolean; pressed?: boolean; disabled?: boolean } = {}) => (
    <Button key={key} size="icon" variant={o.primary ? "primary" : o.pressed ? "subtle" : "ghost"} aria-pressed={o.pressed} disabled={busy || o.disabled} title={label} aria-label={label} onClick={on}>
      <Icon />
    </Button>
  );
  return (
    <div
      ref={ref}
      role="toolbar"
      onPointerDown={(e) => e.stopPropagation()}
      onDoubleClick={(e) => e.stopPropagation()}
      className="absolute z-10 flex w-max cursor-default items-center gap-1 rounded-lg border border-border bg-surface p-1 shadow-xl"
    >
      {TOOLS.map(([id, Icon]) => button(id, t(`tool.${id}`), Icon, () => setTool(id), { pressed: tool === id }))}
      <Line />
      <div className="px-1" aria-label={t("tool.color")}>
        <Swatches value={color} onChange={setColor} colors={COLORS} />
      </div>
      <Line />
      <div role="group" aria-label={t("tool.size")} className="flex gap-1">
        {SIZES.map((s) => button(s, t(`tool.size.${s}`), () => <span className="rounded-full bg-current" style={{ width: DOT[s], height: DOT[s] }} />, () => setSize(s), { pressed: size === s }))}
      </div>
      <Line />
      {button("undo", t("tool.undo"), Undo2, () => onAction("undo"), { disabled: !history.past.length })}
      {button("redo", t("tool.redo"), Redo2, () => onAction("redo"), { disabled: !history.future.length })}
      <Line />
      {button("copy", t("capture.copy"), Copy, () => onAction("copy"), { primary: true })}
      {button("save", t("capture.save"), Save, () => onAction("save"))}
      {button("cancel", t("capture.cancel"), X, () => onAction("cancel"))}
    </div>
  );
});
Toolbar.displayName = "Toolbar";
