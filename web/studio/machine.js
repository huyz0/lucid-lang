// Project only the declarations we can edit losslessly. Keep line indices in
// the original document, including comments and unsupported blocks.
const token = /"(?:\\.|[^"\\])*"|#.*|\b[A-Za-z_]\w*\b/g;
export function replaceName(line, old, name) {
  return line.replace(token, (t) => (t === old ? name : t));
}
export function code(line) {
  return line.replace(token, (t) => (t.startsWith("#") ? "" : t)).trimEnd();
}
// Variant labels share a line with their type and often with each other.
// Keep exact columns so navigation and edits can distinguish those labels.
export function variantsOf(lines, top) {
  const result = new Map();
  for (const [k, line] of top.entries()) {
    const head = lines[line].match(
      /^type\s+(\w+)\s*=\s*([A-Za-z_]\w*)\s*(.*)$/,
    );
    if (!head) continue;
    const end = top[k + 1] ?? lines.length;
    const parts = [line];
    for (let i = line + 1; i < end; i++)
      if (/^\s+\|/.test(lines[i])) parts.push(i);
    if (
      !/^[|(]/.test(head[3]) &&
      (head[3] ||
        (parts.length === 1 &&
          (!/^[a-z]/.test(head[2]) || /^(bool|int)$/.test(head[2]))))
    )
      continue;
    const values = [];
    for (const i of parts) {
      for (const m of lines[i].matchAll(/[=|]\s*([A-Za-z_]\w*)/g)) {
        values.push({
          name: m[1],
          line: i,
          col: m.index + m[0].length - m[1].length,
          kind: "state",
          owner: null,
        });
      }
    }
    result.set(line, values);
  }
  return result;
}

export function propertyName(line) {
  const token = line.match(/^\s*expect\s+"((?:[^"\\]|\\.)*)"\s*:/);
  return token?.[1].replace(/\\(.)/g, (_, c) =>
    c === "n" ? "\n" : c === "t" ? "\t" : c,
  );
}

export function parse(source) {
  const lines = source.split("\n"),
    clean = lines.map(code);
  // Logical lines follow Lucid's lexer. Never treat a continuation as a
  // new declaration or statement, even when it is flush left.
  const heads = new Map();
  const continuation = new Set();
  let depth = 0,
    start = 0;
  for (const [i, s] of clean.entries()) {
    if (depth === 0) start = i;
    else continuation.add(i);
    for (const token of s.matchAll(/"(?:\\.|[^"\\])*"|[()[\]{}]/g)) {
      if (token[0][0] === '"') continue;
      depth = Math.max(0, depth + ("([{".includes(token[0]) ? 1 : -1));
    }
    heads.set(start, i + 1);
  }
  const top = clean.flatMap((s, i) =>
    /^\S/.test(s) && !continuation.has(i) ? [i] : [],
  );
  const types = new Map(),
    vars = [],
    actions = [];
  for (const [k, i] of top.entries()) {
    const s = clean[i];
    const type = s.match(/^type\s+(\w+)\s*=\s*(\w+(?:\s*\|\s*\w+)*)$/);
    if (type && !clean.slice(i + 1, top[k + 1]).some(Boolean)) {
      types.set(type[1], { decl: i, states: type[2].split(/\s*\|\s*/) });
    }
    const v = s.match(/^var\s+(\w+)\s*:\s*(\w+)\s*=\s*(\w+)$/);
    if (v) vars.push({ name: v[1], type: v[2], initial: v[3], line: i });
    const a = s.match(/^action\s+(\w+)\s*:$/);
    if (a) {
      const body = [];
      for (let j = i + 1; j < (top[k + 1] ?? lines.length); j++)
        if (clean[j]) body.push(j);
      actions.push({ name: a[1], line: i, body });
    }
  }
  const variants = variantsOf(clean, top);
  const machines = [];
  for (const v of vars) {
    const t = types.get(v.type);
    if (
      !t ||
      !variants.has(t.decl) ||
      !t.states.includes(v.initial) ||
      new Set(t.states).size !== t.states.length
    )
      continue;
    const edges = [];
    for (const a of actions) {
      if (a.body.length !== 2) continue;
      const [guard, write] = a.body;
      const from = clean[guard].match(
        /^\s+when\s+(\w+)\s*==\s*(\w+)(?:\s+and\s+(.+))?$/,
      );
      const to = clean[write].match(/^\s+(\w+)\s*=\s*(\w+)$/);
      if (
        from?.[1] !== v.name ||
        to?.[1] !== v.name ||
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

export function insertBlock(doc, block, declaration = false) {
  const { lines, clean, top } = doc;
  let i =
    top.find((n) =>
      (declaration
        ? /^(action|actor|expect|view|done|monitor)\b/
        : /^(expect|view|done)\b/
      ).test(clean[n]),
    ) ?? lines.length;
  while (i > 0 && !clean[i - 1]) i--;
  const result = lines.slice();
  result.splice(i, 0, ...(i ? [""] : []), block, ...(lines[i] ? [""] : []));
  return result.join("\n");
}

export function updateEdge(doc, m, edge, name, from, to, guard) {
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
  lines[edge.line] = lines[edge.line].replace(/^(action\s+)\w+/, "$1" + name);
  if (edge.guard !== guard)
    lines[g] = lines[g].replace(
      code(lines[g]),
      code(lines[g]).replace(/(when\s+).+$/, (_, prefix) => prefix + condition),
    );
  else lines[g] = lines[g].replace(/(==\s*)\w+/, (_, prefix) => prefix + from);
  lines[w] = lines[w].replace(/(=\s*)\w+/, (_, prefix) => prefix + to);
  return lines.join("\n");
}

export function removeLines(doc, indices) {
  const remove = new Set(indices);
  const last = Math.max(...indices);
  if (doc.lines[last + 1] === "") remove.add(last + 1);
  else if (doc.lines[indices[0] - 1] === "") remove.add(indices[0] - 1);
  return doc.lines
    .flatMap((s, i) => {
      if (!remove.has(i)) return [s];
      const comment = s.slice(code(s).length);
      return comment.trim() ? [comment] : [];
    })
    .join("\n");
}
