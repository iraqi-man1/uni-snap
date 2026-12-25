import type { Rect } from "../lib/coords";
import { HANDLES, type Handle } from "../lib/selection";

const HIT = 16;
const DOT = 8;
const CURSOR: Record<Handle, string> = {
  nw: "nwse-resize", se: "nwse-resize", ne: "nesw-resize", sw: "nesw-resize", n: "ns-resize", s: "ns-resize", e: "ew-resize", w: "ew-resize",
};

/**
 * The outline and, with the select tool, the draggable inside and eight handles. The hit areas are
 * larger than the dots. `cursor` wins while the pointer is over an annotation.
 */
export function SelectionFrame({ box, handles, cursor }: { box: Rect; handles: boolean; cursor: string | null }) {
  const frame = <div className="snap-frame" style={{ left: box.x, top: box.y, width: box.w, height: box.h }} />;
  if (!handles) return frame;
  return (
    <>
      <div data-drag="move" className="absolute" style={{ left: box.x, top: box.y, width: box.w, height: box.h, cursor: cursor ?? "move" }} />
      {frame}
      {HANDLES.map((h) => {
        const corner = h.length === 2;
        const wide = h === "n" || h === "s";
        const x = h.includes("w") ? box.x : h.includes("e") ? box.x + box.w : box.x + box.w / 2;
        const y = h.includes("n") ? box.y : h.includes("s") ? box.y + box.h : box.y + box.h / 2;
        // Along an edge the whole edge can be grabbed, not only its dot.
        const w = corner ? HIT : wide ? Math.max(HIT, box.w - HIT) : HIT;
        const height = corner ? HIT : wide ? HIT : Math.max(HIT, box.h - HIT);
        return (
          <div key={h} data-drag={h} className="absolute grid place-items-center" style={{ left: x - w / 2, top: y - height / 2, width: w, height, cursor: cursor ?? CURSOR[h], zIndex: corner ? 1 : 0 }}>
            <span className="pointer-events-none rounded-full border border-accent bg-white shadow" style={{ width: DOT, height: DOT }} />
          </div>
        );
      })}
    </>
  );
}
