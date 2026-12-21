import { atIndex, required } from "./guards.ts";
import type * as T from "./types.ts";
import type { Issue } from "./diagnostics.ts";
import { keys } from "./shortcuts.ts";
import {
  gutter,
  GutterMarker,
  WidgetType,
  Decoration,
  EditorView,
  showTooltip,
} from "@codemirror/view";
import { RangeSet, StateEffect, StateField } from "@codemirror/state";
import { foldedRanges } from "@codemirror/language";
import { problems, setProblems, problemTip } from "./diagnostics.ts";

const warning = (d: Issue) => d.severity === "warning";
const strongest = (items: Issue[]) =>
  items.find((d) => !warning(d)) ?? atIndex(items, 0);
const describe = (items: Issue[]) =>
  items
    .map(
      (d) =>
        (warning(d) ? "Warning" : "Error") +
        " · Line " +
        d.line +
        " — " +
        d.message,
    )
    .join("\n");

function symbol(icon: T.Icon, issue: Issue) {
  return icon(warning(issue) ? "TriangleAlert" : "CircleX");
}
function groupBy<K>(items: Issue[], key: (issue: Issue) => K) {
  const groups = new Map<K, Issue[]>();
  for (const d of items) {
    const k = key(d);
    if (!groups.has(k)) groups.set(k, []);
    required(groups.get(k), "groups.get(k)").push(d);
  }
  return groups;
}

export const showProblem = StateEffect.define<Issue | null>();
const detail = StateField.define<ReturnType<typeof problemTip> | null>({
  create: () => null,
  update(value, tr) {
    if (
      tr.docChanged ||
      tr.selection ||
      tr.effects.some((e) => e.is(setProblems))
    )
      return null;
    const effect = tr.effects.find((e) => e.is(showProblem));
    return effect ? (effect.value ? problemTip([effect.value]) : null) : value;
  },
  provide: (field) => showTooltip.from(field),
});

class Indicator extends GutterMarker {
  items: Issue[];
  icon: (name: string) => string;
  visit: (issue: Issue) => void;
  fix: (issues: Issue[], anchor: DOMRect) => void;
  constructor(
    items: Issue[],
    icon: Indicator["icon"],
    visit: Indicator["visit"],
    fix: Indicator["fix"],
  ) {
    super();
    this.items = items;
    this.icon = icon;
    this.visit = visit;
    this.fix = fix;
  }
  eq(other: Indicator) {
    return (
      this.items.length === other.items.length &&
      this.items.every((d, i) => d === other.items[i])
    );
  }
  toDOM() {
    const el = document.createElement("button"),
      d = strongest(this.items);
    el.className = warning(d) ? "warn" : "bad";
    el.title = describe(this.items);
    el.innerHTML = symbol(this.icon, d);
    el.onmousedown = (e) => {
      e.preventDefault();
    };
    el.onclick = (e) => {
      e.stopPropagation();
      this.visit(d);
    };
    if (!this.items.some((d) => d.fixes.length)) return el;
    const group = document.createElement("span");
    group.className = "gutterActions";
    const bulb = document.createElement("button");
    bulb.className = "fixBulb";
    bulb.title = keys("Quick fixes (Alt+Enter or Ctrl+.)");
    bulb.setAttribute("aria-haspopup", "menu");
    bulb.innerHTML = this.icon("Lightbulb");
    bulb.onmousedown = (e) => {
      e.preventDefault();
    };
    bulb.onclick = (e) => {
      e.stopPropagation();
      this.fix(this.items, bulb.getBoundingClientRect());
    };
    group.append(el, bulb);
    return group;
  }
}

export function problemGutter(
  icon: T.Icon,
  visit: Indicator["visit"],
  fix: Indicator["fix"],
) {
  let lastItems: Issue[],
    lastFolds: ReturnType<typeof foldedRanges>,
    markers: RangeSet<GutterMarker>;
  return [
    detail,
    EditorView.editorAttributes.compute([problems], (state) =>
      state.field(problems).items.some((d) => d.fixes.length)
        ? { class: "hasFixes" }
        : { class: "" },
    ),
    EditorView.domEventHandlers({
      keydown(e, view) {
        if (e.key === "Escape" && view.state.field(detail)) {
          view.dispatch({ effects: showProblem.of(null) });
          return true;
        }
      },
      mousedown(e, view) {
        if (view.state.field(detail))
          view.dispatch({ effects: showProblem.of(null) });
      },
    }),
    gutter({
      class: "cm-issues",
      markers(view) {
        const { state } = view,
          items = state.field(problems).items,
          folds = foldedRanges(state);
        if (lastItems === items && lastFolds === folds) return markers;
        lastItems = items;
        lastFolds = folds;
        const groups = groupBy(items, (d) => {
          let pos = d.from;
          folds.between(d.from, d.from, (a, b) => {
            if (a < pos && d.from <= b) pos = a;
          });
          return state.doc.lineAt(pos).from;
        });
        return (markers = RangeSet.of(
          Array.from(groups, ([pos, hits]) =>
            new Indicator(hits, icon, visit, fix).range(pos),
          ),
          true,
        ));
      },
    }),
  ];
}

class Message extends WidgetType {
  items: Issue[];
  constructor(items: Issue[]) {
    super();
    this.items = items;
  }
  toDOM() {
    const el = document.createElement("span"),
      d = strongest(this.items);
    el.className = "issueMessage " + (warning(d) ? "warn" : "bad");
    el.title = describe(this.items);
    el.textContent =
      d.message +
      (this.items.length > 1 ? "  +" + (this.items.length - 1) : "");
    return el;
  }
}
export const inlineMessages = EditorView.decorations.compute(
  [problems],
  (state) => {
    const byLine = groupBy(state.field(problems).items, (d) => d.line);
    return Decoration.set(
      Array.from(byLine, ([line, hits]) =>
        Decoration.widget({ widget: new Message(hits), side: 2 }).range(
          state.doc.line(line).to,
        ),
      ),
      true,
    );
  },
);

export function placeMarkers(view: EditorView) {
  const ruler = required(
    document.getElementById("issueRuler"),
    'document.getElementById("issueRuler")',
  );
  if (ruler.hidden || !ruler.children.length) return;
  view.requestMeasure({
    key: ruler,
    read(view) {
      const height = Math.max(view.contentHeight, view.scrollDOM.clientHeight);
      const padding = view.documentPadding.top;
      const scale = view.scrollDOM.clientHeight / height;
      const top =
        view.scrollDOM.getBoundingClientRect().top -
        ruler.getBoundingClientRect().top;
      return Array.from(
        ruler.querySelectorAll<HTMLElement>(":scope > *"),
        (el): [HTMLElement, number] => {
          const line = view.state.doc.line(Number(el.dataset.line));
          const block = view.lineBlockAt(line.from);
          return [
            el,
            Math.max(
              5,
              Math.min(
                view.scrollDOM.clientHeight - 5,
                (padding + block.top + block.height / 2) * scale,
              ),
            ) + top,
          ];
        },
      );
    },
    write(positions) {
      for (const [el, y] of positions) el.style.top = y + "px";
    },
  });
}
export function displayProblems(editor: T.StudioEditor, icon: T.Icon) {
  const summary = required(
      document.getElementById("issueSummary"),
      'document.getElementById("issueSummary")',
    ),
    ruler = required(
      document.getElementById("issueRuler"),
      'document.getElementById("issueRuler")',
    );
  const issues = editor.issues;
  required(
    document.getElementById("fixAll"),
    'document.getElementById("fixAll")',
  ).hidden = !issues.some((d) => d.fixes.length);
  summary.replaceChildren();
  ruler.replaceChildren();
  summary.hidden = ruler.hidden = !issues.length;
  if (!issues.length) return;
  function button(
    host: HTMLElement,
    html: string,
    title: string,
    action: () => void,
  ) {
    const el = document.createElement("button");
    el.title = title;
    el.setAttribute("aria-label", title);
    el.innerHTML = html;
    el.onclick = action;
    host.append(el);
    return el;
  }
  for (const warn of [false, true]) {
    const hits = issues.filter((d) => warning(d) === warn);
    if (!hits.length) continue;
    const label = (warn ? "warning" : "error") + (hits.length === 1 ? "" : "s");
    const count = button(
      summary,
      symbol(icon, atIndex(hits, 0)) + hits.length,
      hits.length + " " + label + " · Go to first",
      () => {
        editor.visit(atIndex(hits, 0));
      },
    );
    count.className = warn ? "warn" : "bad";
  }
  button(summary, icon("ChevronUp"), "Previous problem (Shift+F8)", () => {
    editor.stepProblem(-1);
  });
  button(summary, icon("ChevronDown"), "Next problem (F8)", () => {
    editor.stepProblem(1);
  });
  for (const [line, hits] of groupBy(issues, (d) => d.line)) {
    const d = strongest(hits);
    const mark = button(ruler, "", describe(hits), () => {
      editor.visit(d);
    });
    mark.className = warning(d) ? "warn" : "bad";
    mark.dataset.line = String(line);
  }
  editor.placeMarkers();
}

// Board members are already buttons. Give their inner actions keyboard
// support without placing native buttons inside one another.
function action(nested: boolean) {
  const el = document.createElement(nested ? "span" : "button");
  if (nested) {
    el.tabIndex = 0;
    el.setAttribute("role", "button");
    el.onkeydown = (e) => {
      if (e.key === " " || e.key === "Enter") {
        e.preventDefault();
        e.stopPropagation();
        el.click();
      }
    };
  }
  el.onpointerdown = (e) => {
    e.stopPropagation();
  };
  return el;
}

export function fixControl(
  hits: Issue[],
  editor: T.StudioEditor,
  icon: T.Icon,
  nested = false,
) {
  const el = action(nested);
  el.className = "issueFix";
  el.innerHTML = icon("Lightbulb");
  el.title = "Quick fixes · " + describe(hits.filter((d) => d.fixes.length));
  el.setAttribute("aria-label", el.title);
  el.setAttribute("aria-haspopup", "menu");
  el.onclick = (e) => {
    e.stopPropagation();
    editor.quickFix(hits, el.getBoundingClientRect());
  };
  return el;
}

export function badge(
  host: HTMLElement,
  hits: Issue[],
  editor: T.StudioEditor,
  icon: T.Icon,
  inherited = false,
) {
  if (!hits.length) return;
  const nested = host.matches("button");
  const d = strongest(hits),
    el = action(nested);
  const fixable = hits.some((issue) => issue.fixes.length);
  const group = fixable ? document.createElement("span") : el;
  group.className =
    "issueBadge " +
    (warning(d) ? "warn" : "bad") +
    (inherited ? " inherited" : "");
  el.innerHTML = symbol(icon, d) + (hits.length > 1 ? hits.length : "");
  el.title = describe(hits);
  el.setAttribute("aria-label", "Go to " + el.title);
  el.onclick = (e) => {
    e.stopPropagation();
    editor.visit(d);
  };
  if (fixable) {
    el.className = "issueJump";
    group.append(el, fixControl(hits, editor, icon, nested));
  }
  host.append(group);
}
