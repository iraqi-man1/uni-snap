/** What the toolbar and the canvas share: the objects with their history, the tool and the style. */
import { create } from "zustand";
import { usePrefs } from "@blueprint/settings/prefs";
import { commit, newHistory, redo, undo, type History } from "./history";
import { put, type Annotation } from "./objects";

export type Tool = "select" | "arrow";
export type StrokeSize = "s" | "m" | "l";

export const COLORS = ["#e5342b", "#f0a020", "#1f9d61", "#2374e1", "#15181e"];
export const SIZES: StrokeSize[] = ["s", "m", "l"];
/** Widest part of an arrow, in CSS pixels, so it looks the same on every monitor. */
const WIDTH: Record<StrokeSize, number> = { s: 5, m: 8, l: 13 };

interface Style { color: string; size: StrokeSize }

/** The last used style, checked because it comes from storage. */
function lastStyle(): Style {
  const s = usePrefs.getState().getCustom<Partial<Style>>("style", {});
  return {
    color: COLORS.find((c) => c === s.color) ?? COLORS[0],
    size: SIZES.find((x) => x === s.size) ?? "m",
  };
}

interface Editor extends Style {
  history: History<Annotation[]>;
  selected: number | null;
  tool: Tool;
  /** Called for each new capture. */
  reset(): void;
  setTool(tool: Tool): void;
  select(id: number | null): void;
  /** Records an object, new or changed, as one undo step, and selects it. */
  commit(o: Annotation): void;
  remove(): void;
  undo(): void;
  redo(): void;
  /** Applies to new objects and to the selected one. */
  setColor(color: string): void;
  setSize(size: StrokeSize): void;
}

export const strokeWidth = (size: StrokeSize) => WIDTH[size] * window.devicePixelRatio;

export const useEditor = create<Editor>((set, get) => {
  const step = (move: (h: History<Annotation[]>) => History<Annotation[]>) => {
    const history = move(get().history);
    set({ history, selected: history.present.some((o) => o.id === get().selected) ? get().selected : null });
  };
  const restyle = (style: Partial<Style>, change: Partial<Pick<Annotation, "color" | "width">>) => {
    set(style);
    usePrefs.getState().setCustom("style", { color: get().color, size: get().size });
    const o = get().history.present.find((x) => x.id === get().selected);
    if (o && Object.entries(change).some(([k, v]) => o[k as "color" | "width"] !== v)) get().commit({ ...o, ...change });
  };
  return {
    history: newHistory([]),
    selected: null,
    tool: "select",
    color: COLORS[0],
    size: "m",
    reset: () => set({ history: newHistory([]), selected: null, tool: "select", ...lastStyle() }),
    setTool: (tool) => set({ tool }),
    select: (selected) => set({ selected }),
    commit: (o) => set({ history: commit(get().history, put(get().history.present, o)), selected: o.id }),
    remove: () => {
      const { history, selected } = get();
      if (history.present.some((o) => o.id === selected)) step((h) => commit(h, h.present.filter((o) => o.id !== selected)));
    },
    undo: () => step(undo),
    redo: () => step(redo),
    setColor: (color) => restyle({ color }, { color }),
    setSize: (size) => restyle({ size }, { width: strokeWidth(size) }),
  };
});
