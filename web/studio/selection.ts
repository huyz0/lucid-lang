import { elementOf, required } from "./guards.ts";
import type * as T from "./types.ts";
import type { StudioEditor, SourceSpan } from "./editor.ts";
// Model line indices are zero-based and ends are exclusive. Expression
// offsets already use the same UTF-16 coordinates as CodeMirror.
export function sourceSpan(
  editor: StudioEditor,
  node: { line?: number; end?: number; from?: number; to?: number },
): SourceSpan {
  if (typeof node.from === "number")
    return { from: node.from, to: node.to ?? node.from, precise: true };
  if (node.line == null) throw new Error("Missing source location");
  const doc = editor.state.doc;
  return {
    from: doc.line(node.line + 1).from,
    to: doc.line(node.end ?? node.line + 1).to,
  };
}

export function selectVisual(
  editor: StudioEditor,
  element: HTMLElement | null,
  span: SourceSpan | null,
  fromCode = false,
) {
  document
    .querySelectorAll<HTMLElement>("#builder .linkedNode")
    .forEach((el) => {
      el.classList.remove("linkedNode");
    });
  if (element) {
    for (let el: HTMLElement | null = element; el; el = el.parentElement) {
      el.classList.remove("closed", "folded");
      if (el.id === "builder") break;
    }
    element.classList.add("linkedNode");
    if (fromCode && !element.closest<HTMLElement>("#world"))
      element.scrollIntoView({ block: "nearest", inline: "nearest" });
  }
  editor.highlight(span, !fromCode);
}

export function boardTargets(
  world: HTMLElement,
  m: import("./machine.ts").Machine | T.SystemModel,
  editor: StudioEditor,
) {
  const targets: { el: HTMLElement; span: SourceSpan }[] = [];
  function add(
    el: Element | null,
    node: Parameters<typeof sourceSpan>[1] | undefined,
  ) {
    if (el && node)
      targets.push({
        el: elementOf(el, HTMLElement),
        span: sourceSpan(editor, node),
      });
  }
  for (const card of world.querySelectorAll<HTMLElement>("[data-key]")) {
    const name = required(card.dataset.key, "card.dataset.key");
    if (!m.system) {
      const line = editor.state.doc.line(m.decl + 1);
      const word = Array.from<RegExpExecArray>(line.text.matchAll(/\w+/g)).find(
        (t) => t.index > line.text.indexOf("=") && t[0] === name,
      );
      if (word) {
        const from = line.from + word.index;
        add(card, { from, to: from + name.length });
      }
      if (name === m.initial) add(card, m);
      continue;
    }
    const node = m.node(name);
    if (!node) continue;
    add(card, node);
    if (node.kind === "actor") {
      for (const el of card.querySelectorAll<HTMLElement>("[data-member]"))
        add(el, node.items[Number(el.dataset.member)]);
      for (const el of card.querySelectorAll<HTMLElement>("[data-step]"))
        add(el, node.process?.steps?.[Number(el.dataset.step)]);
    } else
      add(
        card.querySelector<HTMLElement>("[data-type]"),
        m.types.get(node.type) ?? node,
      );
  }
  for (const el of world.querySelectorAll<HTMLElement>(".edgeLabel")) {
    const edge = m.edges[Number(el.dataset.edge)];
    if (!edge) continue;
    add(el, {
      line: edge.line,
      end: (("body" in edge ? edge.body.at(-1) : undefined) ?? edge.line) + 1,
    });
  }
  return targets;
}

export function panToNode(
  board: HTMLElement,
  el: HTMLElement,
  layout: T.Board,
  transform: () => void,
) {
  const box = board.getBoundingClientRect(),
    node = el.getBoundingClientRect();
  const shift = (p: number, size: number, min: number, space: number) =>
    p < min + 8 || p + size > min + space - 8
      ? min + Math.max(8, (space - size) / 2) - p
      : 0;
  layout.x += shift(node.left, node.width, box.left, box.width);
  layout.y += shift(node.top, node.height, box.top, box.height - 44);
  transform();
}
