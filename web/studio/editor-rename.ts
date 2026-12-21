import type { TransactionSpec } from "@codemirror/state";
import type { DecorationSet } from "@codemirror/view";
import type { ResolvedRename } from "./rename.ts";
import { EditorView, WidgetType, Decoration } from "@codemirror/view";
import { StateField, StateEffect } from "@codemirror/state";
import { isolateHistory } from "@codemirror/commands";
import { atCursor } from "./rename.ts";
import { editLabel } from "./inline.ts";
import { renameKey } from "./shortcuts.ts";

const show = StateEffect.define<DecorationSet>();
const editing = StateField.define({
  create: () => Decoration.none,
  update(current, tr) {
    for (const e of tr.effects) if (e.is(show)) return e.value;
    return tr.docChanged ? Decoration.none : current;
  },
  provide: (f) => EditorView.decorations.from(f),
});

class NameWidget extends WidgetType {
  plan: ResolvedRename;
  notify: (message: string) => void;
  constructor(plan: ResolvedRename, notify: (message: string) => void) {
    super();
    this.plan = plan;
    this.notify = notify;
  }
  toDOM(view: EditorView) {
    const wrapper = document.createElement("span"),
      label = document.createElement("span");
    let restore = false;
    label.addEventListener("keydown", (e) => {
      restore = e.key === "Escape";
    });
    wrapper.className = "cm-nameEdit";
    wrapper.append(label);
    const plan = this.plan;
    label.textContent = plan.name;
    const doc = view.state.doc;
    const finish = (next: string | null, focus: boolean) => {
      if (
        view.state.doc !== doc ||
        view.state.field(editing) === Decoration.none
      )
        return;
      const spec: TransactionSpec = { effects: show.of(Decoration.none) };
      if (next != null && next !== plan.name) {
        const changes = view.state.changes(plan.changes(next));
        spec.changes = changes;
        spec.selection = { anchor: changes.mapPos(plan.selected[1], 1) };
        spec.annotations = isolateHistory.of("full");
        spec.scrollIntoView = true;
      }
      view.dispatch(spec);
      if (focus) view.focus();
    };
    queueMicrotask(() => {
      if (!label.isConnected) return;
      editLabel(
        label,
        plan.name,
        "Rename " + plan.kind,
        plan.error,
        (value) => {
          finish(value, true);
        },
        () => {
          queueMicrotask(() => {
            finish(null, restore);
          });
        },
      );
      label.addEventListener("keydown", (e) => {
        if (e.key === "Enter" && label.getAttribute("aria-invalid") === "true")
          this.notify(label.title);
      });
    });
    return wrapper;
  }
}
export function editorRename(notify: (message: string) => void) {
  return [
    editing,
    EditorView.domEventHandlers({
      keydown(event, view) {
        if (!renameKey(event) || event.isComposing) return false;
        event.preventDefault();
        const { state } = view;
        const plan = atCursor(state.doc.toString(), state.selection.main.from);
        if ("blocked" in plan) {
          notify(plan.blocked);
          return true;
        }
        const marks = plan.ranges.map(([from, to]) =>
          from === plan.selected[0]
            ? Decoration.replace({
                widget: new NameWidget(plan, notify),
              }).range(from, to)
            : Decoration.mark({ class: "cm-nameUse" }).range(from, to),
        );
        view.dispatch({
          effects: show.of(Decoration.set(marks, true)),
          selection: { anchor: plan.selected[0] },
          scrollIntoView: true,
        });
        return true;
      },
    }),
  ];
}
