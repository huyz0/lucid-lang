import { atIndex, required } from "./guards.ts";
import type { Diagnostic, Issue, Fix } from "./diagnostics.ts";
export type SourceSpan = { from: number; to: number; precise?: boolean };
export type Anchor = Pick<DOMRect, "left" | "right" | "top" | "bottom">;
export interface StudioEditor {
  readonly state: EditorState;
  readonly issues: Issue[];
  notify(message: string): void;
  quickFix(hits: Issue[], anchor: Anchor, fromEditor?: boolean): void;
  fixAll(hits?: Issue[], scope?: string): void;
  applyFixes(edits: Fix[]): void;
  focus(): void;
  placeMarkers(): void;
  toggleMessages(): boolean;
  toggleWrap(): boolean;
  visit(issue: Issue): void;
  stepProblem(dir: number): void;
  set(source: string, state?: EditorState): void;
  problems(items: Diagnostic[]): void;
  undo(): boolean;
  redo(): boolean;
  apply(text: string, cursorPosition?: number): void;
  find(): void;
  highlight(span: SourceSpan | null, reveal?: boolean): void;
  revealLine(line: number, column?: number): void;
  jump(line: number): void;
  readonly breakpoints: Breakpoint[];
  placeBreakpoints(items: Breakpoint[]): void;
  /** Marks the line of a step of the debugger, or none. */
  markStep(line: number | null): void;
}
import { suggestions } from "./autocomplete.ts";
import { editorRename } from "./editor-rename.ts";
import { linkRename } from "./rename.ts";
import {
  problemGutter,
  inlineMessages,
  showProblem,
  placeMarkers,
} from "./problem-ui.ts";
import { linkPointRename } from "./point-references.ts";
import { openFixes } from "./quick-fixes.ts";
import {
  breakpoints,
  breakpointsOf,
  markStep,
  placeBreakpoints,
  type Breakpoint,
} from "./breakpoints.ts";
import { diagnostics, setProblems, offset, problems } from "./diagnostics.ts";
import { folding } from "./folding.ts";
import {
  EditorView,
  Decoration,
  keymap,
  lineNumbers,
  highlightActiveLine,
  highlightActiveLineGutter,
  drawSelection,
} from "@codemirror/view";
import {
  indentUnit,
  foldedRanges,
  foldable,
  unfoldEffect,
  foldEffect,
} from "@codemirror/language";
import {
  EditorState,
  StateField,
  StateEffect,
  Compartment,
} from "@codemirror/state";
import {
  history,
  undo,
  redo,
  isolateHistory,
  defaultKeymap,
  historyKeymap,
  indentWithTab,
} from "@codemirror/commands";
import { searchKeymap, openSearchPanel } from "@codemirror/search";

const link = StateEffect.define<SourceSpan | null>();
const linkedSource = StateField.define({
  create: () => Decoration.none,
  update(value, tr) {
    if (tr.docChanged) return Decoration.none;
    for (const effect of tr.effects)
      if (effect.is(link)) {
        if (!effect.value) return Decoration.none;
        const { from, to, precise } = effect.value,
          doc = tr.state.doc;
        const marks = [];
        for (let i = doc.lineAt(from).number; i <= doc.lineAt(to).number; i++)
          marks.push(
            Decoration.line({ class: "cm-linkedLine" }).range(doc.line(i).from),
          );
        if (precise && from < to)
          marks.push(
            Decoration.mark({ class: "cm-linkedToken" }).range(from, to),
          );
        return Decoration.set(marks, true);
      }
    return value;
  },
  provide: (field) => EditorView.decorations.from(field),
});

const tokens =
  /@[A-Za-z_]\w*|#[^\n]*|"(?:\\.|[^"\\\n])*"?|\b(?:model|type|var|action|actor|expect|when|then|process|view|done|channel|const|on|monitor|count|as|show|if|else|choose|send|receive|return|let|for|in)\b|\b(?:possible|eventually|always|never|until|and|or|not|all|some|is|true|false)\b|\b(?:[A-Z]\w*|\d+)\b|[=+\-<>!|]+/g;
const colors = EditorView.decorations.compute(["doc"], ({ doc }) => {
  const spans = [];
  for (const m of doc.toString().matchAll(tokens)) {
    const t = m[0];
    const kind = t.startsWith("@")
      ? "annotation"
      : t.startsWith("#")
        ? "comment"
        : t.startsWith('"')
          ? "string"
          : /^[A-Z]/.test(t)
            ? "name"
            : /^\d/.test(t)
              ? "number"
              : /^(possible|eventually|always|never|until|and|or|not|all|some|is|true|false)$/.test(
                    t,
                  )
                ? "logic"
                : /^[a-z]/.test(t)
                  ? "keyword"
                  : "operator";
    spans.push(
      Decoration.mark({ class: "tok-" + kind }).range(
        m.index,
        m.index + t.length,
      ),
    );
  }
  return Decoration.set(spans);
});
interface Change {
  from: number;
  to: number;
  insert: string;
}
/** The one change between two texts that leaves out what they share. */
function difference(old: string, text: string, at = 0): Change {
  let from = 0,
    end = old.length,
    to = text.length;
  while (from < end && old[from] === text[from]) from++;
  while (end > from && to > from && old[end - 1] === text[to - 1]) {
    end--;
    to--;
  }
  return { from: at + from, to: at + end, insert: text.slice(from, to) };
}
/** Leaves lines alone that did not change, so that breakpoints stay there. */
function byLine(old: string, change: Change): Change[] {
  const before = old.split("\n"),
    after = change.insert.split("\n");
  if (before.length !== after.length) return [change];
  let at = change.from;
  return before.flatMap((line, i) => {
    const start = at;
    at += line.length + 1;
    const next = atIndex(after, i);
    return line === next ? [] : [difference(line, next, start)];
  });
}

export function createEditor(
  parent: HTMLElement,
  changed: (text: string) => void,
  cursor: HTMLElement,
  followBuilder: (pos: number, clicked: boolean, fallback?: SourceSpan) => void,
  followOutline: (pos: number, reveal: boolean) => void,
  icon: (name: string) => string,
  validate: () => void,
  review: (editor: StudioEditor, hits: Issue[], scope: string) => void,
  notify: StudioEditor["notify"],
  breakpointsChanged: () => void,
): StudioEditor {
  function follow(pos: number, clicked = false, fallback?: SourceSpan) {
    followOutline(pos, clicked);
    followBuilder(pos, clicked, fallback);
  }
  const position = (state: EditorState) => {
    const pos = state.selection.main.head,
      line = state.doc.lineAt(pos);
    cursor.textContent = "Ln " + line.number + ", Col " + (pos - line.from + 1);
  };
  const wrapping = new Compartment(),
    lens = new Compartment();
  let inline = false;
  const lensMode = () => (inline ? inlineMessages : []);
  let selectedIssue: Issue;
  let wrap = false;
  const wrapMode = () => (wrap ? EditorView.lineWrapping : []);
  function quickFix(hits: Issue[], anchor: Anchor, fromEditor = false) {
    view.dispatch({ effects: showProblem.of(null) });
    openFixes(
      api,
      hits,
      anchor,
      icon,
      (edit) => {
        api.applyFixes([edit]);
      },
      fromEditor,
    );
  }
  function fixesAtCursor(view: EditorView) {
    const { state } = view;
    const pos = state.selection.main.head,
      line = state.doc.lineAt(pos);
    let end = line.to;
    foldedRanges(state).between(line.from, line.to, (a, b) => {
      if (a === line.to) end = b;
    });
    const hits = api.issues.filter(
      (d) => d.fixes.length && d.from >= line.from && d.from <= end,
    );
    if (!hits.length) return false;
    hits.sort((a, b) => Math.abs(a.from - pos) - Math.abs(b.from - pos));
    quickFix(
      hits,
      view.coordsAtPos(pos) ?? view.dom.getBoundingClientRect(),
      true,
    );
    return true;
  }
  const extensions = [
    indentUnit.of("    "),
    colors,
    history(),
    EditorState.transactionFilter.of(linkPointRename),
    EditorState.transactionFilter.of(linkRename),
    linkedSource,
    editorRename(notify),
    suggestions(icon),
    EditorView.domEventHandlers({
      click(event, view) {
        if (!(event.target instanceof Element)) return;

        if (!event.target.closest<HTMLElement>(".cm-foldPlaceholder"))
          follow(view.state.selection.main.head, true);
      },
    }),
    diagnostics,
    problemGutter(
      icon,
      (d) => {
        api.visit(d);
      },
      (hits, anchor) => {
        quickFix(hits, anchor, true);
      },
    ),
    breakpoints(breakpointsChanged),
    lens.of([]),
    lineNumbers({
      domEventHandlers: {
        mousedown(view, block, event) {
          if (
            !(event instanceof MouseEvent) ||
            event.button !== 0 ||
            event.shiftKey
          )
            return false;
          view.dispatch({
            selection: { anchor: block.from },
            effects: link.of(null),
          });
          view.focus();
          follow(block.from, true);
          return true;
        },
      },
    }),
    folding,
    highlightActiveLine(),
    highlightActiveLineGutter(),
    drawSelection(),
    wrapping.of([]),
    EditorState.tabSize.of(4),
    EditorView.contentAttributes.of({
      "aria-label": "Qedo source",
      spellcheck: "false",
      autocorrect: "off",
    }),
    keymap.of([
      { key: "Alt-Enter", run: fixesAtCursor },
      { key: "Mod-.", run: fixesAtCursor },
      ...defaultKeymap,
      ...historyKeymap,
      ...searchKeymap,
      indentWithTab,
    ]),
    EditorView.updateListener.of((u) => {
      if (u.geometryChanged || u.heightChanged) placeMarkers(u.view);
      if (u.selectionSet || u.docChanged) position(u.state);
      if (u.docChanged) changed(u.state.doc.toString());
      else if (
        u.selectionSet &&
        !u.transactions.some(
          (t) =>
            t.effects.some(
              (e) => e.is(link) || e.is(foldEffect) || e.is(unfoldEffect),
            ) || t.isUserEvent("select.pointer"),
        )
      ) {
        queueMicrotask(() => {
          if (view.state === u.state) follow(u.state.selection.main.head);
        });
      }
    }),
  ];
  const view = new EditorView({ parent });
  const api: StudioEditor = {
    notify,
    quickFix,
    fixAll(hits = api.issues, scope = "Current specification") {
      review(api, hits, scope);
    },
    applyFixes(edits) {
      const anchor = atIndex(edits, 0).from;
      view.dispatch({
        changes: edits.map(({ from, to, insert }) => ({ from, to, insert })),
        selection: { anchor },
        annotations: isolateHistory.of("full"),
        scrollIntoView: true,
      });
      view.focus();
      follow(anchor, true);
      validate();
    },
    focus: () => {
      view.focus();
    },
    get breakpoints() {
      return breakpointsOf(view.state);
    },
    placeBreakpoints(items) {
      placeBreakpoints(view, items);
    },
    markStep(line) {
      markStep(view, line);
    },
    placeMarkers: () => {
      placeMarkers(view);
    },
    get issues() {
      return view.state.field(problems).items;
    },
    toggleMessages() {
      inline = !inline;
      view.dispatch({ effects: lens.reconfigure(lensMode()) });
      return inline;
    },
    visit(d) {
      if (!this.issues.includes(d)) return;
      this.revealLine(d.line, d.column);
      selectedIssue = d;
      view.dispatch({ effects: showProblem.of(d) });
    },
    stepProblem(dir) {
      const items = this.issues;
      if (!items.length) return;
      const pos = view.state.selection.main.head;
      const index = items.indexOf(selectedIssue);
      if (index !== -1 && selectedIssue.from === pos) {
        this.visit(atIndex(items, (index + dir + items.length) % items.length));
        return;
      }
      this.visit(
        dir > 0
          ? (items.find((d) => d.from > pos) ?? atIndex(items, 0))
          : (items.findLast((d) => d.from < pos) ??
              required(items.at(-1), "items.at(-1)")),
      );
    },
    get state() {
      return view.state;
    },
    set(source, state) {
      const next = state || EditorState.create({ doc: source, extensions });
      view.setState(
        next.update({
          effects: [
            wrapping.reconfigure(wrapMode()),
            lens.reconfigure(lensMode()),
            setProblems.of([]),
          ],
        }).state,
      );
      position(view.state);
    },
    toggleWrap() {
      wrap = !wrap;
      view.dispatch({ effects: wrapping.reconfigure(wrapMode()) });
      return wrap;
    },
    problems(items) {
      view.dispatch({ effects: setProblems.of(items) });
    },
    undo: () => undo(view),
    redo: () => redo(view),
    apply(text, cursorPosition) {
      const old = view.state.doc.toString();
      if (text === old) return;
      const change = difference(old, text);
      const { from } = change;
      view.dispatch({
        changes: byLine(old.slice(from, change.to), change),
        selection: { anchor: cursorPosition ?? from },
        scrollIntoView: true,
        annotations: isolateHistory.of("full"),
      });
    },
    find() {
      openSearchPanel(view);
    },
    highlight(span, reveal = false) {
      const effects: StateEffect<unknown>[] = [link.of(span)];
      if (!span) {
        view.dispatch({ effects });
        return;
      }
      const { from, to } = span;
      foldedRanges(view.state).between(from, to, (a, b) => {
        if (a < to && b > from)
          effects.push(unfoldEffect.of({ from: a, to: b }));
      });
      if (reveal)
        effects.push(EditorView.scrollIntoView(from, { y: "center" }));
      view.dispatch({
        effects,
        selection: reveal ? { anchor: from } : undefined,
      });
      if (reveal) followOutline(from, true);
    },
    revealLine(n, column = 1) {
      const doc = view.state.doc;
      const line = doc.line(Math.min(doc.lines, Math.max(1, n)));
      const from = offset(line, column);
      const block = foldable(view.state, line.from, line.to);
      const fallback = { from: line.from, to: block?.to ?? line.to };
      this.highlight({ from, to: fallback.to }, true);
      view.focus();
      follow(from, true, fallback);
    },
    jump(n) {
      const line = view.state.doc.line(
        Math.min(view.state.doc.lines, Math.max(1, n)),
      );
      view.dispatch({
        selection: { anchor: line.from },
        effects: EditorView.scrollIntoView(line.from, { y: "center" }),
      });
      view.focus();
    },
  };
  return api;
}

// Keep lesson previews wrapped in the narrower library pane.
export function createSample(parent: HTMLElement) {
  const view = new EditorView({
    parent,
    extensions: [
      colors,
      lineNumbers(),
      folding,
      EditorState.readOnly.of(true),
      EditorView.editable.of(false),
      EditorView.lineWrapping,
      highlightActiveLine(),
      highlightActiveLineGutter(),
      EditorView.contentAttributes.of({
        "aria-label": "Example source",
        tabindex: "0",
      }),
    ],
  });
  return {
    set(text: string) {
      view.dispatch({
        changes: { from: 0, to: view.state.doc.length, insert: text },
        selection: { anchor: 0 },
      });
      view.scrollDOM.scrollTop = 0;
    },
    jump(index: number) {
      const { from } = view.state.doc.line(index + 1);
      view.dispatch({
        selection: { anchor: from },
        effects: EditorView.scrollIntoView(from, { y: "center" }),
      });
    },
    select() {
      view.focus();
      view.dispatch({ selection: { anchor: 0, head: view.state.doc.length } });
    },
    destroy() {
      view.destroy();
    },
  };
}
