import { atIndex } from "./guards.ts";
import type { Line, Range } from "@codemirror/state";
export interface Diagnostic {
  line?: number;
  column?: number;
  endLine?: number;
  endColumn?: number;
  message: string;
  severity?: string;
  help?: string;
}
export interface Fix {
  from: number;
  to: number;
  line: number;
  insert: string;
  title: string;
}
export interface Issue extends Diagnostic {
  line: number;
  from: number;
  to: number;
  source: Diagnostic;
  fixes: Fix[];
}
import { fixesFor } from "./quick-fixes.ts";
import { StateEffect, StateField } from "@codemirror/state";
import {
  Decoration,
  EditorView,
  hoverTooltip,
  WidgetType,
} from "@codemirror/view";

// Lucid columns count Unicode characters. CodeMirror uses UTF-16 offsets.
export function offset(line: Line, column = 1) {
  return (
    line.from +
    Array.from(line.text)
      .slice(0, Math.max(0, column - 1))
      .join("").length
  );
}
class Missing extends WidgetType {
  toDOM() {
    const el = document.createElement("span");
    el.className = "cm-problem missing";
    el.textContent = "\u00a0";
    return el;
  }
}

export const setProblems = StateEffect.define<Diagnostic[]>();
const empty: { items: Issue[]; marks: typeof Decoration.none } = {
  items: [],
  marks: Decoration.none,
};
export const problems = StateField.define({
  create: () => empty,
  update(value, tr) {
    if (tr.docChanged) return empty;
    const effect = tr.effects.find((e) => e.is(setProblems));
    if (!effect) return value;
    const doc = tr.state.doc,
      items: Issue[] = [],
      marks: Range<Decoration>[] = [];
    for (const d of effect.value) {
      if (!d.line || d.line > doc.lines) continue;
      const line = doc.line(d.line);
      const from = offset(line, d.column);
      const to = d.endColumn
        ? offset(doc.line(d.endLine ?? d.line), d.endColumn)
        : line.to;
      const issue = { ...d, line: d.line, from, to };
      items.push({ ...issue, source: d, fixes: fixesFor(doc, issue) });
      marks.push(
        to > from
          ? Decoration.mark({
              class:
                "cm-problem " +
                (d.severity === "warning" ? "warning" : "error"),
            }).range(from, to)
          : Decoration.widget({ widget: new Missing(), side: 1 }).range(from),
      );
    }
    items.sort((a, b) => a.from - b.from || a.to - b.to);
    return { items, marks: Decoration.set(marks, true) };
  },
  provide: (field) => EditorView.decorations.from(field, (v) => v.marks),
});
export const diagnostics = [
  problems,
  hoverTooltip(
    (view, pos, side) => {
      const hits = view.state
        .field(problems)
        .items.filter(
          ({ from, to }) =>
            pos >= from &&
            pos <= to &&
            (from === to ||
              !((pos === from && side < 0) || (pos === to && side > 0))),
        );
      return hits.length ? problemTip(hits) : null;
    },
    {
      hoverTime: 250,
      hideOn: (tr) =>
        tr.docChanged || tr.effects.some((e) => e.is(setProblems)),
    },
  ),
];
export function problemTip(hits: Issue[]) {
  return {
    pos: atIndex(hits, 0).from,
    end: atIndex(hits, 0).to,
    above: true,
    create() {
      const dom = document.createElement("div");
      dom.className = "checkerTip";
      for (const d of hits) {
        const label = document.createElement("b"),
          warning = d.severity === "warning";
        label.className = warning ? "warn" : "bad";
        label.textContent =
          (warning ? "Warning" : "Error") + " · Line " + d.line;
        dom.append(label, document.createTextNode(d.message));
        if (d.help) {
          const help = document.createElement("small");
          help.textContent = d.help;
          dom.append(help);
        }
      }
      return { dom };
    },
  };
}
