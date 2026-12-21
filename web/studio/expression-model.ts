import { required } from "./guards.ts";
export type ExpressionTuple = [
  string,
  string,
  number,
  number,
  ExpressionTuple[],
];
export interface Expression {
  role: string;
  kind: string;
  from: number;
  to: number;
  text: string;
  children: Expression[];
}
// Rust spans count UTF-8 bytes. CodeMirror and JavaScript count UTF-16 units.
export function project(source: string, tree: ExpressionTuple[]) {
  const offsets = new Map<number, number>();
  let bytes = 0,
    chars = 0;
  for (const char of source) {
    offsets.set(bytes, chars);
    const cp = required(char.codePointAt(0), "char.codePointAt(0)");
    bytes += cp < 128 ? 1 : cp < 2048 ? 2 : cp < 65536 ? 3 : 4;
    chars += char.length;
  }
  offsets.set(bytes, chars);
  function visit([role, kind, a, b, children]: ExpressionTuple): Expression {
    const from = offsets.get(a),
      to = offsets.get(b);
    if (from === undefined || to === undefined)
      throw new Error("Expression span is outside the source");
    return {
      role,
      kind,
      from,
      to,
      children: children.map(visit),
      text: source.slice(from, to),
    };
  }
  return tree.map(visit);
}

export const families = [
  ["and", "or", "implies"],
  ["==", "!=", "<", "<=", ">", ">=", "in", "not in", "subset of"],
  ["+", "-", "*", "/", "mod", "|", "&", ".."],
  ["until", "leads to"],
  ["always", "eventually", "never", "possible", "next", "conserved"],
  ["all", "some", "sum", "count", "map", "for each"],
];
export function operator(node: Expression, source: string) {
  const [left, right] = node.children;
  let start = node.from,
    end = left?.from;
  if (node.kind === "binary") {
    if (!left || !right) return;
    start = left.to;
    end = right.from;
  } else if (!["unary", "quantifier"].includes(node.kind)) return;
  const gap = source
    .slice(start, end)
    .replace(/#[^\n]*/g, (s) => " ".repeat(s.length));
  const match = gap.match(
    /not\s+in\b|subset\s+of\b|leads\s+to\b|for\s+each\b|\w+|==|!=|<=|>=|\.\.|[+*/&|<>-]/,
  );
  if (!match) return;
  const name = match[0].replace(/\s+/g, " ");
  const choices =
    node.kind === "unary" && ["not", "-", "was", "enabled"].includes(name)
      ? [name]
      : families.find((group) => group.includes(name));
  if (!choices) return;
  return {
    name,
    choices,
    from: start + required(match.index, "match.index"),
    to: start + required(match.index, "match.index") + match[0].length,
  };
}

// Parenthesize operands when changing precedence so a subtree stays together.
export function changeOperator(
  source: string,
  node: Expression,
  op: NonNullable<ReturnType<typeof operator>>,
  next: string,
) {
  const splice = (a: number, b: number) => source.slice(a, b);
  if (node.kind !== "binary")
    return splice(node.from, op.from) + next + splice(op.to, node.to);
  const [l, r] = node.children;
  if (!l || !r) return node.text;
  if (/^[a-z]/.test(next)) {
    if (l.to === op.from) next = " " + next;
    if (r.from === op.to) next += " ";
  }
  const protect = (n: Expression) =>
    ["binary", "conditional", "quantifier", "unary"].includes(n.kind) &&
    !enclosed(n.text)
      ? "(" + n.text + ")"
      : n.text;
  const text =
    splice(node.from, l.from) +
    protect(l) +
    splice(l.to, op.from) +
    next +
    splice(op.to, r.from) +
    protect(r) +
    splice(r.to, node.to);
  return enclosed(node.text) ? text : "(" + text + ")";
}
function enclosed(text: string) {
  if (!text.startsWith("(") || !text.endsWith(")")) return false;
  let d = 0;
  for (const m of text.matchAll(/"(?:\\.|[^"\\])*"|#[^\n]*|[()]/g)) {
    if (m[0] === "(") d++;
    if (m[0] === ")" && --d === 0) return m.index === text.length - 1;
  }
  return false;
}
export function splitLines(node: Expression, source: string, indent: string) {
  if (node.text.includes("#"))
    return "(\n" + indent + "    " + node.text + "\n" + indent + ")";
  const [a, b] = node.children;
  if (node.kind === "binary") {
    if (!a || !b) return node.text;
    const op = source.slice(a.to, b.from).trim();
    return (
      "(\n" +
      indent +
      "    " +
      a.text +
      "\n" +
      indent +
      "    " +
      op +
      " " +
      b.text +
      "\n" +
      indent +
      ")"
    );
  }
  return "(\n" + indent + "    " + node.text + "\n" + indent + ")";
}
