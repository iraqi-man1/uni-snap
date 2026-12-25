/** The text being typed: a real text box, so input methods, Arabic shaping and the caret just work. */
import { useEffect, useRef } from "react";
import { useEditor } from "../annotate/editor";
import { directionOf, FONT_FAMILY, FONT_WEIGHT, LINE_HEIGHT, textBox } from "../annotate/text";

export function TextEditor() {
  const o = useEditor((s) => s.editing);
  const ref = useRef<HTMLTextAreaElement>(null);
  const id = o?.id;
  useEffect(() => {
    const el = ref.current;
    el?.focus();
    el?.setSelectionRange(el.value.length, el.value.length);
  }, [id]);
  if (!o) return null;

  const dpr = window.devicePixelRatio;
  const box = textBox(o);
  const dir = directionOf(o.text, "ltr");
  const room = o.width; // for the caret and the next letter
  return (
    <textarea
      key={id}
      ref={ref}
      dir={dir}
      value={o.text}
      spellCheck={false}
      wrap="off"
      data-testid="text"
      onChange={(e) => useEditor.getState().type(e.target.value)}
      // Losing the focus to another window does not end typing.
      onBlur={() => document.hasFocus() && useEditor.getState().finish()}
      onPointerDown={(e) => e.stopPropagation()}
      onMouseDown={(e) => e.stopPropagation()}
      onDoubleClick={(e) => e.stopPropagation()}
      className="absolute m-0 block cursor-text resize-none overflow-hidden whitespace-pre border-0 bg-transparent p-0 outline-dashed outline-1 outline-offset-4 outline-accent"
      style={{
        left: (dir === "rtl" ? box.x - room : box.x) / dpr,
        top: box.y / dpr,
        width: (box.w + room) / dpr,
        height: box.h / dpr,
        color: o.color,
        font: `${FONT_WEIGHT} ${o.width / dpr}px/${LINE_HEIGHT} ${FONT_FAMILY}`,
        textAlign: dir === "rtl" ? "right" : "left",
        // Each line reads in its own direction, as in drawText.
        unicodeBidi: "plaintext",
      }}
    />
  );
}
