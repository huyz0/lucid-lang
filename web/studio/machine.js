const token = /"(?:\\.|[^"\\])*"|#.*|\b[A-Za-z_]\w*\b/g;
export function code(line) {
  return line.replace(token, (t) => (t.startsWith("#") ? "" : t)).trimEnd();
}
export function parse(source) {
  const lines = source.split("\n"),
    clean = lines.map(code);
  // Logical lines follow Lucid's lexer. Never treat a continuation as a
  // new declaration or statement, even when it is flush left.
  const heads = new Map();
  let depth = 0,
    start = 0;
  for (const [i, s] of clean.entries()) {
    if (depth === 0) start = i;
    for (const token of s.matchAll(/"(?:\\.|[^"\\])*"|[()[\]{}]/g)) {
      if (token[0][0] === '"') continue;
      depth = Math.max(0, depth + ("([{".includes(token[0]) ? 1 : -1));
    }
    heads.set(start, i + 1);
  }
  return {clean, heads};
}
