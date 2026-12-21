import { atIndex } from "./guards.ts";
import type { Transaction } from "@codemirror/state";
import { parse } from "./machine.ts";
import { appearance } from "./appearance.ts";

// Match only declarations and whole endpoint tokens in a single positions
// map. Mask comments with spaces to keep offsets in the original document.
function entries(
  source: string,
  scope: (r: import("./appearance.ts").Rule) => boolean,
) {
  const doc = parse(source);
  const rule = appearance(doc).rules.find(
    (r) => r.kind === "positions" && scope(r),
  );
  if (!rule) return [];
  const start = doc.lines
    .slice(0, rule.line)
    .reduce((n, s) => n + s.length + 1, 0);
  const text = doc.clean
    .slice(rule.line, rule.end)
    .map((s, i) => s.padEnd(atIndex(doc.lines, rule.line + i).length))
    .join("\n");
  const result = [];
  for (const m of text.matchAll(/"(point|ports) ([^"]+)"\s*:\s*"([^"]*)"/g)) {
    if (atIndex(m, 1) === "point") {
      result.push({
        declaration: true,
        ref: atIndex(m, 2),
        from: start + m.index + 7,
      });
    } else {
      const base = start + m.index + m[0].length - 1 - atIndex(m, 3).length;
      for (const part of atIndex(m, 3).matchAll(/[^|\s]+/g))
        result.push({ ref: part[0], from: base + part.index });
    }
  }
  return result;
}

export function renameInSource(
  source: string,
  group: string,
  { ref, next }: { ref: string; next: string },
) {
  const target = group ? JSON.stringify(group) : "graph";
  const edits = entries(source, (r) => r.target === target).filter(
    (e) => e.ref === ref,
  );
  if (!edits.some((e) => e.declaration)) return;
  for (const { from } of edits.reverse())
    source = source.slice(0, from) + next + source.slice(from + ref.length);
  return source;
}

// Apply linked edits in the same CodeMirror transaction so a single undo
// restores both the point name and the references. Ignore bulk replacements.
export function linkPointRename(tr: Transaction) {
  if (!tr.docChanged || !(tr.isUserEvent("input") || tr.isUserEvent("delete")))
    return tr;
  const changes: { from: number; to: number; a: number; b: number }[] = [];
  tr.changes.iterChanges((from, to, a, b) => {
    changes.push({ from, to, a, b });
  });
  const [change] = changes;
  if (changes.length !== 1 || !change) return tr;
  const { from, to, a, b } = change,
    old = tr.startState.doc.lineAt(from);
  if (to > old.to || !old.text.includes('"point ')) return tr;
  const line = tr.newDoc.lineAt(a);
  if (b > line.to) return tr;
  for (const m of old.text.matchAll(
    /"point ((?:S\d+|R\d+:\d+|G\d+:\d+:\d+)\.)(\w*)"/g,
  )) {
    const pos = old.from + m.index + 7 + atIndex(m, 1).length;
    if (from < pos || to > pos + atIndex(m, 2).length) continue;
    const ref = atIndex(m, 1) + atIndex(m, 2);
    const name = tr.newDoc.sliceString(
      pos,
      pos + atIndex(m, 2).length + (b - a) - (to - from),
    );
    if (!/^\w*$/.test(name)) continue;
    const next = atIndex(m, 1) + name;
    const items = entries(
      tr.newDoc.toString(),
      (r) => line.number - 1 >= r.line && line.number - 1 < r.end,
    );
    const declarations = items.filter(
      (e) => e.declaration && (e.ref === ref || e.ref === next),
    );
    if (
      declarations.length !== 1 ||
      atIndex(declarations, 0).from !== pos - atIndex(m, 1).length
    )
      return tr;
    const changes = items
      .filter((e) => !e.declaration && e.ref === ref)
      .map((e) => ({
        from: e.from + atIndex(m, 1).length,
        to: e.from + ref.length,
        insert: name,
      }));
    if (changes.length) return [tr, { changes, sequential: true }];
  }
  return tr;
}
