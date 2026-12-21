import { atIndex, required } from "./guards.ts";
import type { ParsedSpec } from "./machine.ts";
import type { Actor } from "./system-model.ts";
export interface FlowNode {
  kind: string;
  line: number;
  end: number;
  indent: string;
  children: FlowNode[];
  branches: FlowNode[];
  headEnd?: number;
  text?: string;
  value?: string;
  parent?: FlowNode;
  owner?: FlowNode;
  block?: boolean;
}
// Each node owns a contiguous range of source lines. Branches have the same
// indentation as their if, but travel with it during a drag or wrap.
export function processTree(doc: ParsedSpec, actor: Actor) {
  const p = actor.process;
  if (!p) throw new Error("Cannot build flow without a process");
  const root: FlowNode = {
    kind: "process",
    line: p.line,
    end: p.end,
    indent: actor.indent,
    children: [],
    branches: [],
  };
  const stack = [root],
    byLine = new Map([[root.line, root]]);
  for (let line = p.line + 1; line < p.end; line++) {
    if (doc.continuation.has(line)) continue;
    const headEnd = doc.heads.get(line) ?? line + 1;
    const source = doc.clean.slice(line, headEnd).join(" ");
    if (!source) continue;
    const indent = source.match(/^\s*/)?.[0] ?? "",
      text = source.trim();
    while (
      stack.length > 1 &&
      required(stack.at(-1), "stack.at(-1)").indent.length >= indent.length
    )
      stack.pop();
    const parent = required(stack.at(-1), "stack.at(-1)");
    const header = text.match(/^(loop|else|if|elif|match|case|for)\b(.*):$/);
    const step = text.match(/^(then|when|stop)\b(.*)$/);
    const match = header || step;
    const kind = match?.[1] ?? "statement";
    const node: FlowNode = {
      kind,
      line,
      headEnd,
      end: headEnd,
      indent,
      text,
      value: match ? atIndex(match, 2).trim() : text,
      children: [],
      branches: [],
      parent,
      block: !!header,
    };
    const previous = parent.children.at(-1);
    if (["elif", "else"].includes(kind) && previous?.kind === "if") {
      node.owner = previous;
      previous.branches.push(node);
    } else parent.children.push(node);
    for (const ancestor of stack) ancestor.end = headEnd;
    byLine.set(line, node);
    stack.push(node);
  }
  return { root, byLine };
}
export const lastLine = (n: FlowNode) => n.branches.at(-1)?.end ?? n.end;
export const childIndent = (n: FlowNode, actor: Actor) =>
  n.children[0]?.indent ?? n.indent + actor.indent;

export function moveBlock(
  doc: ParsedSpec,
  actor: Actor,
  node: FlowNode,
  parent: FlowNode,
  index: number,
) {
  if (node.owner || node.kind === "case" || parent.kind === "match") return;
  const end = lastLine(node);
  if (parent.line >= node.line && parent.line < end) return;
  if (index >= node.line && index <= end && parent === node.parent) return;
  const lines = doc.lines.slice();
  const indent = childIndent(parent, actor);
  const moved = lines
    .slice(node.line, end)
    .map((line) =>
      line.startsWith(node.indent)
        ? indent + line.slice(node.indent.length)
        : line,
    );
  const fallback =
    node.parent !== parent && node.parent?.children.length === 1
      ? [node.indent + "assert true"]
      : [];
  lines.splice(node.line, end - node.line, ...fallback);
  if (index >= end) index -= end - node.line - fallback.length;
  lines.splice(index, 0, ...moved);
  return lines.join("\n");
}
