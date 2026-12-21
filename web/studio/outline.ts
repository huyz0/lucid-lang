import { atIndex, hasKey, required } from "./guards.ts";
import type * as T from "./types.ts";
interface Entry {
  button: HTMLButtonElement;
  parent: Entry | null;
  nested?: HTMLElement;
  expand?: (open: boolean) => void;
}
interface Item {
  kind: string;
  line: number;
  end: number;
  indent?: number;
  label: string;
  text: string;
  col?: number;
  children: Item[];
}
import { propertyName } from "./machine.ts";
import { processName } from "./rename.ts";
import { bindDeclaration } from "./inline.ts";
import { badge } from "./problem-ui.ts";
const symbols = {
  model: "Box",
  type: "Shapes",
  state: "Circle",
  var: "Variable",
  actor: "Box",
  action: "Zap",
  expect: "Flag",
  channel: "ArrowRightLeft",
  const: "Variable",
  monitor: "BookOpen",
  def: "CodeXml",
  process: "Workflow",
  then: "Play",
  loop: "RotateCcw",
  for: "RotateCcw",
  if: "Workflow",
  match: "Workflow",
  when: "Flag",
  on: "ArrowRightLeft",
};

// Logical heads keep a multiline condition or expression on one outline row.
function structure(doc: T.ParsedSpec) {
  const root: { children: Item[] } = { children: [] },
    stack: Item[] = [];
  let model: Item | null | undefined;
  for (const [line, end] of doc.heads) {
    const first = atIndex(doc.clean, line);
    if (/^\s+\|/.test(first) && stack.at(-1)?.kind === "type") continue;
    if (!first) continue;
    const indent = first.length - first.trimStart().length;
    const text = doc.clean
      .slice(line, end)
      .map((s) => s.trim())
      .filter(Boolean)
      .join(" ");
    const kind = text.match(/^\w+/)?.[0] ?? "statement";
    const branch = kind === "elif" || kind === "else";
    while (stack.length) {
      const parent = required(stack.at(-1), "stack.at(-1)");
      if (required(parent.indent, "parent.indent") < indent) break;
      if (parent.indent === indent) {
        // A named step owns following statements at the same indentation.
        if (parent.kind === "then" && kind !== "then" && !branch) break;
        if (parent.kind === "if" && branch) break;
      }
      stack.pop();
    }
    if (kind === "model") model = null;
    const parent = stack.at(-1) ?? model ?? root;
    const declaration = text.match(
      /^(?:model|type|var|actor|action|expect|channel|const|monitor|def|then|scenario)\s+(?:"([^"]+)"|(\w+))/,
    );
    const label =
      propertyName(first) ??
      declaration?.[1] ??
      declaration?.[2] ??
      (kind === "process"
        ? processName(atIndex(doc.lines, line)) || "Process"
        : kind === "loop"
          ? "Loop"
          : text.replace(/:$/, ""));
    const node: Item = { kind, label, text, indent, line, end, children: [] };
    for (const v of doc.variants.get(line) ?? []) {
      node.children.push({
        kind: "state",
        label: v.name,
        text: v.name,
        line: v.line,
        end: v.line + 1,
        col: v.col,
        children: [],
      });
    }
    parent.children.push(node);
    if (kind === "model") model = node;
    else stack.push(node);
  }
  return root.children;
}

export function createOutline(
  panel: HTMLElement,
  icon: T.Icon,
  choose: (line: number, column: number) => void,
) {
  const files = new WeakMap<T.Draft, Set<string>>();
  let variants: { col: number; end: number; entry: Entry }[][] = [],
    rows: (Entry | null)[] = [],
    active: Entry | null;
  panel.setAttribute("aria-label", "Specification outline");

  function follow(line: number, reveal = false, column: number = 0) {
    const entry =
      variants[line]?.find((v) => column >= v.col && column <= v.end)?.entry ??
      rows[line];
    active?.button.removeAttribute("aria-current");
    active = entry ?? null;
    if (!entry) return;
    entry.button.setAttribute("aria-current", "location");
    if (reveal) panel.hidden = false;
    for (let ancestor = entry.parent; ancestor; ancestor = ancestor.parent)
      if (ancestor.nested?.hidden) ancestor.expand?.(true);
    if (!panel.clientHeight) return;
    const bounds = panel.getBoundingClientRect(),
      item = entry.button.getBoundingClientRect();
    if (item.top < bounds.top) panel.scrollTop += item.top - bounds.top;
    else if (item.bottom > bounds.bottom)
      panel.scrollTop += item.bottom - bounds.bottom;
  }

  function render(file: T.Draft, doc: T.ParsedSpec, editor: T.StudioEditor) {
    if (!files.has(file)) files.set(file, new Set());
    const folded = required(files.get(file), "files.get(file)");
    rows = [];
    variants = [];
    active = null;
    function group(
      nodes: Item[],
      parent: Entry | null,
      path: string,
      depth: number,
    ) {
      const list = document.createElement("ul");
      const occurrences = new Map<string, number>();
      for (const node of nodes) {
        const { kind, label, line, end, children } = node;
        const item = document.createElement("li"),
          row = document.createElement("div"),
          button = document.createElement("button");
        const entry: {
          button: HTMLButtonElement;
          parent: typeof parent;
          nested?: HTMLElement;
          expand?: (open: boolean) => void;
        } = { button, parent };
        if (node.col != null) {
          (variants[line] ??= []).push({
            col: node.col,
            end: node.col + label.length,
            entry,
          });
          rows[line] ??= parent;
        } else for (let i = line; i < end; i++) rows[i] = entry;
        row.className = "outlineRow";
        item.style.setProperty("--depth", String(depth));
        button.dataset.kind = kind;
        button.title = node.text + " · Line " + (line + 1);
        button.className = "outlineItem";
        const caption = document.createElement("span");
        caption.textContent = label;
        if (node.col != null) caption.dataset.column = String(node.col);
        if (hasKey(symbols, kind)) button.innerHTML = icon(symbols[kind]);
        button.append(caption);
        button.onclick = (e) => {
          if (e.detail < 2) choose(line + 1, (node.col ?? 0) + 1);
        };
        if (
          [
            "actor",
            "channel",
            "action",
            "var",
            "then",
            "process",
            "const",
            "type",
            "def",
            "expect",
            "state",
          ].includes(kind)
        )
          bindDeclaration(button, caption, line, editor);
        if (children.length) {
          const name = JSON.stringify([kind, label]);
          const index = occurrences.get(name) ?? 0;
          occurrences.set(name, index + 1);
          const key = path + "/" + name + index;
          const toggle = document.createElement("button");
          toggle.className = "outlineToggle";
          toggle.innerHTML = icon("ChevronRight");
          const nested = group(children, entry, key, depth + 1);
          nested.id = "outline-children-" + line;
          toggle.setAttribute("aria-controls", nested.id);
          entry.expand = (open) => {
            nested.hidden = !open;
            toggle.setAttribute("aria-expanded", String(open));
            toggle.title = (open ? "Collapse " : "Expand ") + label;
            if (open) folded.delete(key);
            else folded.add(key);
          };
          entry.expand(!folded.has(key));
          toggle.onclick = () => entry.expand?.(nested.hidden);
          row.append(toggle);
          item.append(nested);
          entry.nested = nested;
        }
        button.onkeydown = (e) => {
          if (e.key === "ArrowLeft") {
            if (entry.nested && !entry.nested.hidden) entry.expand?.(false);
            else parent?.button.focus();
          } else if (e.key === "ArrowRight") {
            if (entry.nested?.hidden) entry.expand?.(true);
            else
              entry.nested
                ?.querySelector<HTMLButtonElement>(".outlineItem")
                ?.focus();
          } else if (e.key === "ArrowDown" || e.key === "ArrowUp") {
            const visible = Array.from(
              panel.querySelectorAll<HTMLButtonElement>(".outlineItem"),
            ).filter((el) => !el.closest<HTMLElement>("[hidden]"));
            visible[
              visible.indexOf(button) + (e.key === "ArrowDown" ? 1 : -1)
            ]?.focus();
          } else return;
          e.preventDefault();
        };
        row.append(button);
        item.prepend(row);
        list.append(item);
      }
      return list;
    }
    panel.replaceChildren(group(structure(doc), null, "", 0));
  }
  function problems(editor: T.StudioEditor) {
    panel.querySelectorAll<HTMLElement>(".issueBadge").forEach((el) => {
      el.remove();
    });
    const groups: Map<Entry, import("./diagnostics.ts").Issue[]> = new Map();
    for (const d of editor.issues) {
      for (let entry = rows[d.line - 1]; entry; entry = entry.parent) {
        if (!groups.has(entry)) groups.set(entry, []);
        required(groups.get(entry), "groups.get(entry)").push(d);
      }
    }
    for (const [entry, hits] of groups)
      badge(
        required(entry.button.parentElement, "entry.button.parentElement"),
        hits,
        editor,
        icon,
        !hits.some((d) => rows[d.line - 1] === entry),
      );
  }
  return { render, follow, problems };
}
