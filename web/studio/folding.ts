import { atIndex, required } from "./guards.ts";
import type { Text, Range } from "@codemirror/state";
type Row = { indent?: number; number: number; from: number; to: number };
import { EditorView, Decoration, keymap } from "@codemirror/view";
import { foldGutter, foldKeymap, foldService } from "@codemirror/language";
import { code } from "./machine.ts";

// CodeMirror documents are immutable. Reuse fold ranges across gutter queries,
// selection changes and scroll events until the document changes.
const cache = new WeakMap<
  Text,
  {
    ranges: Map<number, { from: number; to: number }>;
    guides: { number: number; end: number; indent: number }[];
    source: { line: Row; indent: number; blank: boolean }[];
  }
>();
function structure(doc: Text) {
  if (cache.has(doc)) return required(cache.get(doc), "cache.get(doc)");
  const ranges = new Map<number, { from: number; to: number }>(),
    blocks = [],
    pairs = [],
    source = [];
  let lastCode;
  function record(first: Row, last: Row | undefined) {
    if (!last || last.number <= first.number) return;
    const prev = ranges.get(first.from);
    if (!prev || prev.to < last.to)
      ranges.set(first.from, { from: first.to, to: last.to });
  }
  for (let i = 1; i <= doc.lines; i++) {
    const line = doc.line(i),
      text = code(line.text),
      indent = line.text.match(/^ */)?.[0].length ?? 0;
    source.push({ line, indent, blank: !line.text.trim() });
    if (!text) continue;
    if (!pairs.length) {
      while (
        blocks.length &&
        indent <= required(blocks.at(-1), "blocks.at(-1)").indent
      )
        record(required(blocks.pop(), "blocks.pop()").line, lastCode);
      if (lastCode && indent > lastCode.indent)
        blocks.push({ line: lastCode, indent: lastCode.indent });
    }
    for (const token of text.matchAll(/"(?:\\.|[^"\\])*"|[()[\]{}]/g)) {
      const char = atIndex(token[0], 0);
      if (char === '"') continue;
      if ("([{".includes(char)) pairs.push(line);
      else if (pairs.length) record(required(pairs.pop(), "pairs.pop()"), line);
    }
    lastCode = { number: line.number, from: line.from, to: line.to, indent };
  }
  for (const b of blocks) record(b.line, lastCode);
  const guides = [];
  for (const { line, indent } of source) {
    const range = ranges.get(line.from);
    if (range)
      guides.push({
        number: line.number,
        end: doc.lineAt(range.to).number,
        indent,
      });
  }
  const result = { ranges, guides, source };
  cache.set(doc, result);
  return result;
}

const indentGuides = EditorView.decorations.compute(
  ["doc", "selection"],
  (state) => {
    const { source, guides } = structure(state.doc);
    const caret = state.doc.lineAt(state.selection.main.head).number;
    const active = guides.findLast((g) => g.number <= caret && g.end >= caret);
    const marks: string[][] = [];
    for (const g of guides) {
      const tone = g === active ? "var(--guide-active)" : "var(--guide)";
      for (let i = g.number; i < g.end; i++) {
        const row = atIndex(source, i);
        if (!row.blank && row.indent <= g.indent) continue;
        const backgrounds = marks[i] ?? (marks[i] = []);
        backgrounds.push(
          "linear-gradient(" +
            tone +
            "," +
            tone +
            ") " +
            g.indent +
            "ch 0 / 1px 100% no-repeat",
        );
      }
    }
    const decorations: Range<Decoration>[] = [];
    marks.forEach((layers, i) => {
      const { line, indent } = atIndex(source, i);
      decorations.push(
        Decoration.line({
          class: "cm-guided",
          attributes: {
            style:
              "--guides:" + layers.join(",") + ";--indent:" + indent + "ch",
          },
        }).range(line.from),
      );
    });
    return Decoration.set(decorations);
  },
);

export const folding = [
  foldService.of(
    (state, from) => structure(state.doc).ranges.get(from) ?? null,
  ),
  foldGutter({
    markerDOM(open) {
      const el = document.createElement("span");
      el.className = "foldChevron";
      el.title = open ? "Collapse block" : "Expand block";
      el.setAttribute("aria-expanded", String(open));
      return el;
    },
  }),
  keymap.of(foldKeymap),
  indentGuides,
];
