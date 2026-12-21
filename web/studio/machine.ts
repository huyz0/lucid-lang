import { atIndex } from "./guards.ts";
interface Variant {
  name: string;
  line: number;
  col: number;
  kind: "state";
  owner: unknown;
}
interface Action {
  name: string;
  line: number;
  body: number[];
}
export interface Edge extends Action {
  from: string;
  to: string;
  guard: string;
}
export interface Machine {
  system?: false;
  name: string;
  type: string;
  initial: string;
  line: number;
  decl: number;
  states: string[];
  edges: Edge[];
}
// Project only the declarations we can edit losslessly. Keep line indices in
// the original document, including comments and unsupported blocks.
const token = /"(?:\\.|[^"\\])*"|#.*|\b[A-Za-z_]\w*\b/g;
export function replaceName(line: string, old: string, name: string) {
  return line.replace(token, (t) => (t === old ? name : t));
}
export function code(line: string) {
  return line.replace(token, (t) => (t.startsWith("#") ? "" : t)).trimEnd();
}
// Variant labels share a line with their type and often with each other.
// Keep exact columns so navigation and edits can distinguish those labels.
export function variantsOf(lines: string[], top: number[]) {
  const result = new Map<number, Variant[]>();
  for (const [k, line] of top.entries()) {
    const head = atIndex(lines, line).match(
      /^type\s+(\w+)\s*=\s*([A-Za-z_]\w*)\s*(.*)$/,
    );
    if (!head) continue;
    const end = top[k + 1] ?? lines.length;
    const parts = [line];
    for (let i = line + 1; i < end; i++)
      if (/^\s+\|/.test(atIndex(lines, i))) parts.push(i);
    if (
      !/^[|(]/.test(atIndex(head, 3)) &&
      (head[3] ||
        (parts.length === 1 &&
          (!/^[a-z]/.test(atIndex(head, 2)) ||
            /^(bool|int)$/.test(atIndex(head, 2)))))
    )
      continue;
    const values: Variant[] = [];
    for (const i of parts) {
      for (const m of atIndex(lines, i).matchAll(/[=|]\s*([A-Za-z_]\w*)/g)) {
        values.push({
          name: atIndex(m, 1),
          line: i,
          col: m.index + m[0].length - atIndex(m, 1).length,
          kind: "state",
          owner: null,
        });
      }
    }
    result.set(line, values);
  }
  return result;
}

export function propertyName(line: string) {
  const token = line.match(/^\s*expect\s+"((?:[^"\\]|\\.)*)"\s*:/);
  return token?.[1]?.replace(/\\(.)/g, (_, c: string) =>
    c === "n" ? "\n" : c === "t" ? "\t" : c,
  );
}

export type ParsedSpec = ReturnType<typeof parse>;
export function parse(source: string) {
  const lines = source.split("\n"),
    clean = lines.map(code);
  // Logical lines follow Lucid's lexer. Never treat a continuation as a
  // new declaration or statement, even when it is flush left.
  const heads = new Map<number, number>();
  const continuation = new Set<number>();
  let depth = 0,
    start = 0;
  for (const [i, s] of clean.entries()) {
    if (depth === 0) start = i;
    else continuation.add(i);
    for (const token of s.matchAll(/"(?:\\.|[^"\\])*"|[()[\]{}]/g)) {
      if (atIndex(token[0], 0) === '"') continue;
      depth = Math.max(0, depth + ("([{".includes(token[0]) ? 1 : -1));
    }
    heads.set(start, i + 1);
  }
  const top = clean.flatMap((s, i) =>
    /^\S/.test(s) && !continuation.has(i) ? [i] : [],
  );
  const types = new Map<string, { decl: number; states: string[] }>(),
    vars: { name: string; type: string; initial: string; line: number }[] = [],
    actions: Action[] = [];
  for (const [k, i] of top.entries()) {
    const s = atIndex(clean, i);
    const type = s.match(/^type\s+(\w+)\s*=\s*(\w+(?:\s*\|\s*\w+)*)$/);
    if (type && !clean.slice(i + 1, top[k + 1]).some(Boolean)) {
      types.set(atIndex(type, 1), {
        decl: i,
        states: atIndex(type, 2).split(/\s*\|\s*/),
      });
    }
    const v = s.match(/^var\s+(\w+)\s*:\s*(\w+)\s*=\s*(\w+)$/);
    if (v)
      vars.push({
        name: atIndex(v, 1),
        type: atIndex(v, 2),
        initial: atIndex(v, 3),
        line: i,
      });
    const a = s.match(/^action\s+(\w+)\s*:$/);
    if (a) {
      const body: number[] = [];
      for (let j = i + 1; j < (top[k + 1] ?? lines.length); j++)
        if (clean[j]) body.push(j);
      actions.push({ name: atIndex(a, 1), line: i, body });
    }
  }
  const variants = variantsOf(clean, top);
  const machines: Machine[] = [];
  for (const v of vars) {
    const t = types.get(v.type);
    if (
      !t ||
      !variants.has(t.decl) ||
      !t.states.includes(v.initial) ||
      new Set(t.states).size !== t.states.length
    )
      continue;
    const edges: Edge[] = [];
    for (const a of actions) {
      if (a.body.length !== 2) continue;
      const [guard, write] = a.body;
      if (guard == null || write == null) continue;
      const from = atIndex(clean, guard).match(
        /^\s+when\s+(\w+)\s*==\s*(\w+)(?:\s+and\s+(.+))?$/,
      );
      const to = atIndex(clean, write).match(/^\s+(\w+)\s*=\s*(\w+)$/);
      if (
        from?.[1] !== v.name ||
        to?.[1] !== v.name ||
        !from[2] ||
        !to[2] ||
        !t.states.includes(from[2]) ||
        !t.states.includes(to[2])
      )
        continue;
      if (from[3] && /\bor\b/.test(from[3]) && !/^\([^()]*\)$/.test(from[3]))
        continue;
      edges.push({ ...a, from: from[2], to: to[2], guard: from[3] || "" });
    }
    machines.push({ ...v, ...t, edges });
  }
  return {
    lines,
    clean,
    machines,
    actions,
    top,
    heads,
    continuation,
    variants,
  };
}

export function insertBlock(
  doc: ParsedSpec,
  block: string,
  declaration = false,
) {
  const { lines, clean, top } = doc;
  let i =
    top.find((n) =>
      (declaration
        ? /^(action|actor|expect|view|done|monitor)\b/
        : /^(expect|view|done)\b/
      ).test(atIndex(clean, n)),
    ) ?? lines.length;
  while (i > 0 && !atIndex(clean, i - 1)) i--;
  const result = lines.slice();
  result.splice(
    i,
    0,
    ...(i ? [""] : []),
    block,
    ...(atIndex(lines, i) ? [""] : []),
  );
  return result.join("\n");
}

export function updateEdge(
  doc: ParsedSpec,
  m: Machine,
  edge: Edge | null,
  name: string,
  from: string,
  to: string,
  guard: string,
) {
  const condition = m.name + " == " + from + (guard ? " and " + guard : "");
  if (!edge)
    return insertBlock(
      doc,
      "action " +
        name +
        ":\n    when " +
        condition +
        "\n    " +
        m.name +
        " = " +
        to,
    );
  const lines = doc.lines.slice(),
    [g, w] = edge.body;
  if (g == null || w == null) return doc.lines.join("\n");
  lines[edge.line] = atIndex(lines, edge.line).replace(
    /^(action\s+)\w+/,
    "$1" + name,
  );
  if (edge.guard !== guard)
    lines[g] = atIndex(lines, g).replace(
      code(atIndex(lines, g)),
      code(atIndex(lines, g)).replace(
        /(when\s+).+$/,
        (_, prefix: string) => prefix + condition,
      ),
    );
  else
    lines[g] = atIndex(lines, g).replace(
      /(==\s*)\w+/,
      (_, prefix: string) => prefix + from,
    );
  lines[w] = atIndex(lines, w).replace(
    /(=\s*)\w+/,
    (_, prefix: string) => prefix + to,
  );
  return lines.join("\n");
}

export function removeLines(doc: ParsedSpec, indices: number[]) {
  const remove = new Set(indices);
  const last = Math.max(...indices);
  if (doc.lines[last + 1] === "") remove.add(last + 1);
  else if (doc.lines[atIndex(indices, 0) - 1] === "")
    remove.add(atIndex(indices, 0) - 1);
  return doc.lines
    .flatMap((s, i) => {
      if (!remove.has(i)) return [s];
      const comment = s.slice(code(s).length);
      return comment.trim() ? [comment] : [];
    })
    .join("\n");
}
