import type { StudioEditor } from "./editor.ts";
import { renameKeys, renameKey } from "./shortcuts.ts";
import { renamePlan } from "./rename.ts";
import { parse } from "./machine.ts";

// Edit the existing text node, keeping the card, icon and surrounding
// controls in place. No separate form or floating input.
export function editLabel(
  label: HTMLElement,
  initial: string,
  description: string,
  validate: (text: string) => string,
  save: (text: string) => void,
  cancel = () => {},
) {
  if (label.isContentEditable) return;
  const original = label.textContent;
  const parent = label.closest<HTMLElement>("button,[tabindex]");
  label.textContent = initial;
  label.contentEditable = "plaintext-only";
  label.setAttribute("role", "textbox");
  label.setAttribute("aria-label", description);
  label.spellcheck = false;
  const events = new AbortController();
  function on<K extends keyof HTMLElementEventMap>(
    type: K,
    fn: (event: HTMLElementEventMap[K]) => void,
  ) {
    label.addEventListener(type, fn, { signal: events.signal });
  }
  function close() {
    events.abort();
    for (const key of [
      "contenteditable",
      "aria-label",
      "role",
      "aria-invalid",
      "title",
    ])
      label.removeAttribute(key);
    label.textContent = original;
  }
  function abort() {
    close();
    cancel();
  }
  function check() {
    const msg = validate(label.textContent);
    label.setAttribute("aria-invalid", String(!!msg));
    label.title = msg || "Enter to save · Escape to cancel";
    return !msg;
  }
  for (const type of ["pointerdown", "click", "dblclick"] as const)
    on(type, (e) => {
      e.stopPropagation();
    });
  on("blur", abort);
  on("input", check);
  on("keydown", (e) => {
    e.stopPropagation();
    if (e.isComposing || !["Escape", "Enter"].includes(e.key)) return;
    e.preventDefault();
    if (e.key === "Escape") {
      abort();
      parent?.focus({ preventScroll: true });
      return;
    }
    if (!check()) return;
    const value = label.textContent;
    close();
    save(value);
  });
  label.focus({ preventScroll: true });
  document.getSelection()?.selectAllChildren(label);
  check();
}

export function editDeclaration(
  label: HTMLElement,
  line: number,
  editor: StudioEditor,
) {
  const source = editor.state.doc.toString();
  const plan = renamePlan(
    parse(source),
    line,
    label.dataset.column === undefined
      ? undefined
      : Number(label.dataset.column),
  );
  if ("blocked" in plan) {
    editor.notify(plan.blocked);
    return;
  }
  editLabel(
    label,
    plan.name || label.textContent,
    "Rename " + plan.kind,
    plan.error,
    (next) => {
      if (next === plan.name || editor.state.doc.toString() !== source) return;
      const text = plan.render(next);
      const pos = text
        .split("\n")
        .slice(0, line)
        .reduce((n, s) => n + s.length + 1, 0);
      if (plan.kind === "state" && "col" in plan) {
        const from = pos + plan.col;
        editor.apply(text, from);
        editor.highlight({ from, to: from + next.length, precise: true }, true);
        return;
      }
      editor.apply(text, pos);
      editor.highlight(
        { from: pos, to: editor.state.doc.line(line + 1).to },
        true,
      );
    },
  );
}

export function bindDeclaration(
  button: HTMLElement,
  label: HTMLElement,
  line: number,
  editor: StudioEditor,
) {
  label.dataset.rename = String(line);
  button.title +=
    (button.title ? " · " : "") +
    "Double-click name or press " +
    renameKeys +
    " to rename";
  button.addEventListener("keydown", (e) => {
    if (renameKey(e)) {
      e.preventDefault();
      e.stopPropagation();
      editDeclaration(label, line, editor);
    }
  });
  button.addEventListener("dblclick", (e) => {
    if (!label.isConnected || document.querySelector("dialog[open]")) return;
    e.stopPropagation();
    e.preventDefault();
    editDeclaration(label, line, editor);
  });
}
