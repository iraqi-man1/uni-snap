/** What the toolbar and the canvas share: the objects with their history, the tool and the style. */
import { create } from "zustand";
import { usePrefs } from "@blueprint/settings/prefs";
import { commit, newHistory, redo, undo, type History } from "./history";
import { put, type Annotation, type Kind, type Text } from "./objects";
import { directionOf, textBox, tidy } from "./text";

export type Tool = "select" | Kind;
export type StrokeSize = "s" | "m" | "l";
interface Style { color: string; size: StrokeSize }

export const KINDS: Kind[] = ["arrow", "text", "rect", "highlight", "pixelate"];
export const COLORS = ["#e5342b", "#f0a020", "#1f9d61", "#2374e1", "#15181e"];
export const SIZES: StrokeSize[] = ["s", "m", "l"];
/** CSS pixels, so a size looks the same on every monitor. See `width` in objects.ts. */
const WIDTH: Record<Kind, Record<StrokeSize, number>> = {
  arrow: { s: 5, m: 8, l: 13 },
  rect: { s: 2, m: 4, l: 7 },
  highlight: { s: 14, m: 22, l: 34 },
  text: { s: 16, m: 24, l: 38 },
  // Large on purpose: small blocks leave text guessable.
  pixelate: { s: 12, m: 18, l: 28 },
};
export const widthOf = (kind: Kind, size: StrokeSize) => WIDTH[kind][size] * window.devicePixelRatio;

/** The last used style of each tool, checked because it comes from storage. */
function lastStyles(): Record<Kind, Style> {
  const saved = usePrefs.getState().getCustom<Partial<Record<Kind, Partial<Style>>>>("styles", {});
  const one = (k: Kind): Style => ({
    color: COLORS.find((c) => c === saved[k]?.color) ?? COLORS[k === "highlight" ? 1 : 0],
    size: SIZES.find((s) => s === saved[k]?.size) ?? "m",
  });
  return Object.fromEntries(KINDS.map((k) => [k, one(k)])) as Record<Kind, Style>;
}

interface Editor {
  history: History<Annotation[]>;
  selected: number | null;
  tool: Tool;
  /** The kind whose style the toolbar shows: the selected object's, else the last tool's. */
  kind: Kind;
  styles: Record<Kind, Style>;
  /** The text being typed. It is in the history only once typing ends. */
  editing: Text | null;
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
  setStyle(patch: Partial<Style>): void;
  edit(o: Text): void;
  type(text: string): void;
  /** Ends typing. Empty text leaves no object behind. */
  finish(): void;
}

let lastId = 0;
export const newId = () => ++lastId;

export const useEditor = create<Editor>((set, get) => {
  const find = (id: number | null) => get().history.present.find((o) => o.id === id);
  const step = (move: (h: History<Annotation[]>) => History<Annotation[]>) => {
    const history = move(get().history);
    set({ history, selected: history.present.some((o) => o.id === get().selected) ? get().selected : null });
  };
  return {
    history: newHistory([]),
    selected: null,
    tool: "select",
    kind: "arrow",
    styles: lastStyles(),
    editing: null,
    reset: () => set({ history: newHistory([]), selected: null, tool: "select", kind: "arrow", styles: lastStyles(), editing: null }),
    setTool: (tool) => {
      get().finish();
      // A new tool starts fresh: its style must not change the object drawn before.
      set(tool === "select" ? { tool } : { tool, kind: tool, selected: null });
    },
    select: (selected) => set({ selected, kind: find(selected)?.type ?? get().kind }),
    commit: (o) => set({ history: commit(get().history, put(get().history.present, o)), selected: o.id, kind: o.type }),
    remove: () => {
      const { selected } = get();
      if (find(selected)) step((h) => commit(h, h.present.filter((o) => o.id !== selected)));
    },
    undo: () => step(undo),
    redo: () => step(redo),
    setStyle: (patch) => {
      const { kind, styles, selected, editing } = get();
      const style = { ...styles[kind], ...patch };
      set({ styles: { ...styles, [kind]: style } });
      usePrefs.getState().setCustom("styles", get().styles);
      const o = find(selected);
      const change = { ...(patch.color && { color: patch.color }), ...(patch.size && { width: widthOf(kind, patch.size) }) };
      if (editing) return set({ editing: { ...editing, ...change } });
      if (o && ((patch.color && o.color !== patch.color) || (change.width && o.width !== change.width))) get().commit({ ...o, ...change });
    },
    edit: (editing) => {
      get().finish();
      set({ editing, selected: null, kind: "text" });
    },
    type: (text) => {
      const o = get().editing;
      if (!o) return;
      const next = { ...o, text };
      // When the direction turns, the text stays where it is and its start moves to the other side.
      const turned = o.text.trim() && directionOf(o.text, "ltr") !== directionOf(text, "ltr");
      if (turned) {
        const box = textBox(o);
        next.x = o.x === box.x ? box.x + box.w : box.x;
      }
      set({ editing: next });
    },
    finish: () => {
      const { editing } = get();
      if (!editing) return;
      set({ editing: null });
      const before = find(editing.id) as Text | undefined;
      const text = tidy(editing.text);
      if (!text) {
        if (before) step((h) => commit(h, h.present.filter((o) => o.id !== editing.id)));
      } else if (!before || before.text !== text || before.color !== editing.color || before.width !== editing.width) get().commit({ ...editing, text });
      else get().select(editing.id);
    },
  };
});
