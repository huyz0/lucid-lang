import * as v from "valibot";
import { atIndex, required } from "./guards.ts";
import type { Transaction } from "@codemirror/state";
type Span = [number, number];
type Group = [string, boolean, Span, ...Span[]];
const span = v.strictTuple([v.number(), v.number()]);
const groupsSchema = v.array(
  v.tupleWithRest([v.string(), v.boolean(), span], span),
);
function readGroups(source: string): Group[] | null {
  const result: unknown = JSON.parse(references(source));
  return v.is(groupsSchema, result) ? result : null;
}
type Blocked = {
  blocked: string;
  error: (name: string) => string;
  name?: never;
  kind?: never;
  render?: never;
  col?: never;
};
export type ResolvedRename = Exclude<ReturnType<typeof prepare>, Blocked>;
import { references } from "./pkg/lucid_wasm_viz.js";
import { propertyName } from "./machine.ts";

const processTag = /#\s*@name\s+([A-Za-z_]\w*)\b/;
export function processName(line: string) {
  return line.match(processTag)?.[1];
}

// The checker returns UTF-16 declaration and use ranges. Index only the
// current document, never reuse offsets from a different draft.
let cachedSource: string, cached: Group[] | null;
function resolve(source: string) {
  if (cachedSource !== source) {
    cached = readGroups(source);
    cachedSource = source;
  }
  return cached;
}
const unavailable = "Fix syntax errors before renaming.";
function blocked(message: string): Blocked {
  return { blocked: message, error: () => message };
}
function identifier(next: string) {
  return /^[A-Za-z_]\w*$/.test(next) && next !== "me" && next !== "_"
    ? ""
    : "Choose a valid Lucid identifier.";
}
function property(source: string, from: number, to: number) {
  return propertyName("expect " + source.slice(from, to) + ":");
}

function prepare(
  source: string,
  groups: Group[],
  group: Group,
  selected: Span,
) {
  const [kind, ambiguous, decl] = group;
  if (ambiguous)
    return blocked(
      "The checker cannot resolve every use of this name unambiguously.",
    );
  const [, , ...uses] = group;
  const ranges = uses.sort((a, b) => a[0] - b[0]);
  const quoted = kind === "property";
  const name = quoted
    ? required(property(source, ...decl), "property(source, ...decl)")
    : source.slice(...decl);
  const replacement = (next: string) => (quoted ? JSON.stringify(next) : next);
  function changes(next: string) {
    const insert = replacement(next);
    return ranges.map(([from, to]) => ({ from, to, insert }));
  }
  function render(next: string) {
    let offset = 0,
      text = "";
    for (const { from, to, insert } of changes(next)) {
      text += source.slice(offset, from) + insert;
      offset = to;
    }
    return text + source.slice(offset);
  }
  // Re-resolve the proposed document and require exactly the same binding
  // for every occurrence, including names outside the edited group. This
  // catches capture even when both versions are well-formed Lucid.
  function error(next: string) {
    if (next === name) return "";
    if (quoted) {
      if (!next.trim() || /[\r\n]/.test(next))
        return "Enter a property name on one line.";
      return groups.some(
        (g) => g[0] === kind && property(source, ...g[2]) === next,
      )
        ? "A property already has this name."
        : "";
    }
    const invalid = identifier(next);
    if (invalid) return invalid;
    const other = readGroups(render(next));
    const conflict =
      "This name is reserved, already used, or would change another binding.";
    if (!other || groups.length !== other.length) return conflict;
    const delta = next.length - name.length;
    const shift = (pos: number) => {
      let lo = 0,
        hi = ranges.length;
      while (lo < hi) {
        const mid = (lo + hi) >> 1;
        if (atIndex(ranges, mid)[1] <= pos) lo = mid + 1;
        else hi = mid;
      }
      return pos + lo * delta;
    };
    for (let i = 0; i < groups.length; i++) {
      const a = atIndex(groups, i),
        b = atIndex(other, i);
      if (a[0] !== b[0] || a[1] !== b[1] || a.length !== b.length)
        return conflict;
      const [, , ...before] = a,
        [, , ...after] = b;
      for (const [j, span] of before.entries())
        if (shift(span[0]) !== after[j]?.[0] || shift(span[1]) !== after[j][1])
          return conflict;
    }
    return "";
  }
  return { name, kind, decl, selected, ranges, changes, render, error };
}

export function atCursor(source: string, pos: number) {
  const groups = resolve(source);
  if (!groups) return blocked(unavailable);
  for (const group of groups) {
    const [, , ...uses] = group;
    const selected = uses.find(([a, b]) => pos >= a && pos <= b);
    if (selected) return prepare(source, groups, group, selected);
  }
  return blocked("Place the cursor on a declaration or a resolved reference.");
}

export function renamePlan(
  doc: { lines: string[]; clean: string[] },
  line: number,
  column?: number,
) {
  const raw = doc.lines[line];
  // Processes have no language identifier. Their optional Studio label
  // lives in a header comment, and has no executable references.
  if (raw == null || doc.clean[line] == null) return blocked(unavailable);
  if (/^\s*process\b/.test(doc.clean[line])) {
    const name = processName(raw) || "";
    return {
      kind: "process",
      name,
      error: identifier,
      render(next: string) {
        const lines = doc.lines.slice();
        lines[line] = name
          ? raw.replace(processTag, (tag) => tag.slice(0, -name.length) + next)
          : atIndex(doc.clean, line) +
            " # @name " +
            next +
            raw.slice(atIndex(doc.clean, line).length);
        return lines.join("\n");
      },
    };
  }
  const source = doc.lines.join("\n"),
    groups = resolve(source);
  if (!groups) return blocked(unavailable);
  const start = doc.lines.slice(0, line).reduce((n, l) => n + l.length + 1, 0);
  const group = groups.find(([kind, , [pos]]) =>
    column == null
      ? pos >= start &&
        pos <= start + raw.length &&
        kind !== "local" &&
        kind !== "state"
      : pos === start + column,
  );
  if (!group)
    return blocked("The checker could not identify this declaration.");
  return {
    ...prepare(source, groups, group, group[2]),
    col: group[2][0] - start,
  };
}

// Direct edits within a declaration also propagate. F2 and builder edits
// are already complete transactions, as are undo and whole-file loads.
export function linkRename(tr: Transaction) {
  if (!tr.docChanged || !(tr.isUserEvent("input") || tr.isUserEvent("delete")))
    return tr;
  let count = 0,
    edit: { from: number; to: number; a: number; b: number } | undefined;
  tr.changes.iterChanges((from, to, a, b) => {
    edit = { from, to, a, b };
    count++;
  });
  if (count !== 1 || !edit) return tr;
  const { from, to, a, b } = edit;
  if (to - from > 256 || b - a > 256) return tr;
  const source = tr.startState.doc.toString(),
    groups = resolve(source);
  const group = groups?.find(
    ([kind, , [start, end]]) =>
      kind !== "property" && start <= from && to <= end,
  );
  if (!groups || !group || group.length <= 3) return tr;
  const plan = prepare(source, groups, group, group[2]);
  if ("blocked" in plan) return tr;
  const [start, end] = plan.decl;
  const next = tr.newDoc.sliceString(start, end + (b - a) - (to - from));
  if (plan.error(next)) return tr;
  const changes = plan
    .changes(next)
    .filter((c) => c.from !== start)
    .map((c) => ({
      ...c,
      from: tr.changes.mapPos(c.from),
      to: tr.changes.mapPos(c.to),
    }));
  return [tr, { changes, sequential: true }];
}
