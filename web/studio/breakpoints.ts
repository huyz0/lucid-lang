import {
  MapMode,
  RangeSet,
  StateEffect,
  StateField,
  type EditorState,
  type Extension,
  type Range,
  type Transaction,
} from "@codemirror/state";
import {
  Decoration,
  EditorView,
  GutterMarker,
  gutter,
  keymap,
} from "@codemirror/view";
import { invertedEffects } from "@codemirror/commands";
import { foldedRanges, unfoldEffect } from "@codemirror/language";

/** A line that the debugger stops at. */
export interface Breakpoint {
  line: number;
  /** The debugger found no step at this line or after it. */
  refused: boolean;
}
interface Placed {
  /** The start of the line. */
  at: number;
  refused: boolean;
}

const replace = StateEffect.define<Breakpoint[]>();
const toggle = StateEffect.define<number>();
/** Puts back the breakpoints of lines that an edit had deleted. */
const restore = StateEffect.define<number[]>({
  map: (places, changes) => places.map((at) => changes.mapPos(at, 1)),
});

/** A breakpoint goes with its line, and is gone when the line is. */
function carried(items: Placed[], tr: Transaction) {
  const lost: number[] = [];
  const lines = new Map<number, Placed>();
  const old = tr.startState.doc;
  const cuts: [number, number][] = [];
  tr.changes.iterChanges((from, to, start, end) => {
    if (start === end) cuts.push([from, to]);
  });
  for (const { at } of items) {
    const next = Math.min(old.lineAt(at).to + 1, old.length);
    const cut = cuts.some(([from, to]) => from <= at && at < to && to >= next);
    const moved = cut ? null : tr.changes.mapPos(at, 1, MapMode.TrackDel);
    const start = moved == null ? null : tr.newDoc.lineAt(moved).from;
    // Without the line break before it, the line is part of the one above.
    const joined = start != null && start < tr.changes.mapPos(at, -1);
    if (start == null || joined || lines.has(start)) lost.push(at);
    // The debugger has not seen the new text yet.
    else lines.set(start, { at: start, refused: false });
  }
  return { kept: [...lines.values()], lost };
}

const placed = StateField.define<Placed[]>({
  create: () => [],
  update(items, tr) {
    if (tr.docChanged) items = carried(items, tr).kept;
    for (const effect of tr.effects) {
      const { doc } = tr.state;
      if (effect.is(toggle)) {
        const at = doc.lineAt(effect.value).from;
        const others = items.filter((item) => item.at !== at);
        items =
          others.length < items.length
            ? others
            : [...others, { at, refused: false }];
      } else if (effect.is(replace)) {
        const lines = new Map<number, Placed>();
        for (const { line, refused } of effect.value) {
          if (line < 1 || line > doc.lines) continue;
          const at = doc.line(line).from;
          lines.set(at, { at, refused });
        }
        items = [...lines.values()];
      } else if (effect.is(restore)) {
        const lines = new Map(items.map((item) => [item.at, item]));
        for (const place of effect.value) {
          const at = doc.lineAt(place).from;
          if (!lines.has(at)) lines.set(at, { at, refused: false });
        }
        items = [...lines.values()];
      } else continue;
      items.sort((a, b) => a.at - b.at);
    }
    return items;
  },
});

class Dot extends GutterMarker {
  readonly refused: boolean;
  constructor(refused: boolean) {
    super();
    this.refused = refused;
  }
  override eq(other: Dot) {
    return other.refused === this.refused;
  }
  override toDOM() {
    const dot = document.createElement("span");
    dot.className = this.refused ? "breakpoint refused" : "breakpoint";
    dot.title = this.refused
      ? "No step of the model is here"
      : "Breakpoint. Click to remove";
    return dot;
  }
}
const dots = [new Dot(false), new Dot(true)] as const;

const follow = StateEffect.define<number | null>();
const current = StateField.define({
  create: () => Decoration.none,
  update(value, tr) {
    if (tr.docChanged) return Decoration.none;
    for (const effect of tr.effects)
      if (effect.is(follow))
        value =
          effect.value == null
            ? Decoration.none
            : Decoration.set(
                Decoration.line({ class: "cm-stepLine" }).range(
                  tr.state.doc.line(effect.value).from,
                ),
              );
    return value;
  },
  provide: (field) => EditorView.decorations.from(field),
});

export function breakpointsOf(state: EditorState): Breakpoint[] {
  return state.field(placed).map(({ at, refused }) => ({
    line: state.doc.lineAt(at).number,
    refused,
  }));
}

/** Puts the breakpoints where the debugger says that they are. */
export function placeBreakpoints(view: EditorView, items: Breakpoint[]) {
  view.dispatch({ effects: replace.of(items) });
}

/** How much of the code stays visible around a step. */
const MARGIN = 60;

/** Marks the line of a step, or none. */
export function markStep(view: EditorView, line: number | null) {
  const { doc } = view.state;
  if (line == null || line < 1 || line > doc.lines) {
    view.dispatch({ effects: follow.of(null) });
    return;
  }
  const { from } = doc.line(line);
  const effects: StateEffect<unknown>[] = [follow.of(line)];
  foldedRanges(view.state).between(from, from, (a, b) => {
    if (a < from) effects.push(unfoldEffect.of({ from: a, to: b }));
  });
  view.dispatch({ effects });
  // Only the code scrolls. On a phone the page would scroll away from the
  // debugger too.
  const { scrollDOM } = view;
  const block = view.lineBlockAt(from);
  const top = block.top + view.documentPadding.top;
  const least = top + block.height + MARGIN - scrollDOM.clientHeight;
  if (top - MARGIN < scrollDOM.scrollTop) scrollDOM.scrollTop = top - MARGIN;
  else if (least > scrollDOM.scrollTop) scrollDOM.scrollTop = least;
}

/** `changed` runs when the person sets or removes a breakpoint. */
export function breakpoints(changed: () => void): Extension {
  const flip = (view: EditorView, at: number) => {
    view.dispatch({ effects: toggle.of(at) });
    changed();
    return true;
  };
  return [
    placed,
    // Undo brings back what an edit deleted.
    invertedEffects.of((tr) => {
      if (!tr.docChanged) return [];
      const { lost } = carried(tr.startState.field(placed), tr);
      return lost.length ? [restore.of(lost)] : [];
    }),
    current,
    gutter({
      class: "cm-breakpoints",
      renderEmptyElements: true,
      markers: (view) => {
        const marks: Range<GutterMarker>[] = view.state
          .field(placed)
          .map(({ at, refused }) => dots[refused ? 1 : 0].range(at));
        return RangeSet.of(marks);
      },
      domEventHandlers: {
        mousedown(view, block, event) {
          if (!(event instanceof MouseEvent) || event.button !== 0)
            return false;
          event.preventDefault();
          return flip(view, block.from);
        },
      },
    }),
    keymap.of([
      {
        key: "F9",
        run: (view) => flip(view, view.state.selection.main.head),
      },
    ]),
  ];
}
