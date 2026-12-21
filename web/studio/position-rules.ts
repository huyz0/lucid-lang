import { atIndex, required } from "./guards.ts";
import type * as T from "./types.ts";
import type * as G from "./geometry.ts";
export interface Point {
  x: number;
  y: number;
}
export interface Position {
  parents: string[];
  x?: number;
  y?: number;
  priority?: number;
  site?: G.Port;
  ports?: G.Port[];
  bends?: Point[];
}
export interface Layout {
  positions: Map<string, Position>;
  saved: boolean;
  serial: number;
  routing: "direct" | "orthogonal";
  invalid: boolean;
  open?: string[];
  page?: number;
  range?: [number, number];
  history?: [number, number][];
}
import { pointId, parsePort, formatPort } from "./ports.ts";
import { parse } from "./machine.ts";
import { appearance, update } from "./appearance.ts";

// Use the existing view widget grammar. Quoted targets are grouping keys
// (including actor copy expressions), while graph is the ungrouped view.
const target = (group: string) => (group ? JSON.stringify(group) : "graph");
const number = "[-+]?(?:\\d+(?:\\.\\d*)?|\\.\\d+)";
const pair = new RegExp("^\\s*(" + number + ")\\s*,\\s*(" + number + ")\\s*$");
const branch = /^\d+:\d+:\d+$/;
const endpoint = "(?:S\\d+|[RP]\\d+:\\d+|G\\d+:\\d+:\\d+)";
const transition = new RegExp(
  "^(?:bend|label|ports) " + endpoint + ">" + endpoint + ":\\d+:\\d+$",
);
export function external(key: string) {
  if (transition.test(key)) return key;
  if (key.startsWith("page:")) return "P" + key.slice(5);
  if (key.startsWith("state:")) return "S" + key.slice(6);
  if (key.startsWith("range:")) return "R" + key.slice(6);
  return "G" + key;
}
function internal(key: string) {
  if (transition.test(key)) return key;
  if (/^S\d+$/.test(key)) return "state:" + key.slice(1);
  if (/^R\d+:\d+$/.test(key)) return "range:" + key.slice(1);
  if (key.startsWith("G") && branch.test(key.slice(1))) return key.slice(1);
}

export function readPositions(model: T.Model, group: string) {
  const rules = model.view.filter(
    (h) =>
      h.widget.join(" ") === "positions" &&
      atIndex(h.targets, 0) === target(group),
  );
  const positions = new Map<string, Position>();
  const session: Layout = {
    positions,
    saved: !!rules.length,
    serial: 1,
    routing: "direct",
    invalid: rules.length > 1,
  };
  if (!rules.length) return session;
  const options: Record<string, string> = atIndex(rules, 0).options;
  const entries = [];
  for (const [path, value] of Object.entries(options)) {
    if (path === "routing") {
      if (value === "direct" || value === "orthogonal") session.routing = value;
      else session.invalid = true;
      continue;
    }
    if (path.startsWith("point ")) {
      const site = parsePort(value);
      if (
        pointId.test(path.slice(6)) &&
        site &&
        "side" in site &&
        site.side &&
        !site.group
      )
        positions.set(path, { parents: [], site });
      else session.invalid = true;
      continue;
    }
    if (path === "open") {
      session.open = value.split(/\s+/).filter((k) => branch.test(k));
      continue;
    }
    if (path === "ranges") {
      // Each step must strictly narrow the previous interval before it can
      // be used to generate worker projection boundaries.
      let range: [number, number] = [0, model.check.states];
      const history = [];
      for (const step of value.split(/\s+/)) {
        const [a, b] = step.split(":").map(Number);
        if (a == null || b == null) {
          session.invalid = true;
          break;
        }
        if (
          !/^\d+:\d+$/.test(step) ||
          a < range[0] ||
          b > range[1] ||
          b <= a ||
          b - a >= range[1] - range[0]
        ) {
          session.invalid = true;
          break;
        }
        history.push(range);
        range = [a, b];
      }
      if (!session.invalid) Object.assign(session, { range, history });
      continue;
    }
    if (path === "page") {
      if (/^\d{1,8}$/.test(value)) session.page = Number(value);
      continue;
    }
    if (
      (path.startsWith("bend ") || path.startsWith("ports ")) &&
      transition.test(path)
    ) {
      const ports = path.startsWith("ports ");
      const bends = value.split("|").map((part) => {
        if (ports) {
          const port = parsePort(part);
          if (port) return port;
        }
        const match = pair.exec(part);
        if (!match || match.slice(1).some((n) => Math.abs(Number(n)) > 1e7))
          return null;
        return { x: Number(match[1]), y: Number(match[2]) };
      });
      if (bends.every(Boolean) && (!ports || bends.length === 2))
        positions.set(path, {
          parents: [],
          [ports ? "ports" : "bends"]: bends,
        });
      else session.invalid = true;
      continue;
    }
    const keys = path.split("/").map(internal);
    const match = pair.exec(value);
    if (
      !keys.every((k) => k != null) ||
      !match ||
      match.slice(1).some((n) => Math.abs(Number(n)) > 1e7)
    ) {
      session.invalid = true;
      continue;
    }
    const key = required(keys.pop(), "keys.pop()");
    entries.push({
      key,
      parents: keys,
      x: Number(match[1]),
      y: Number(match[2]),
    });
  }
  // Coordinates are relative to the enclosing frame. Moving its origin in
  // source moves the whole subtree, even when its children are collapsed.
  for (const entry of entries.sort(
    (a, b) => a.parents.length - b.parents.length,
  )) {
    const { key, parents, x, y } = entry;
    const parent = parents.length
      ? positions.get(parents.at(-1) ?? "")
      : undefined;
    if ((parents.length && !parent) || positions.has(key)) {
      session.invalid = true;
      continue;
    }
    positions.set(key, {
      parents,
      x: x + (parent?.x ?? 0),
      y: y + (parent?.y ?? 0),
      priority: 1,
    });
  }
  return session;
}

export function writePositions(
  source: string,
  group: string,
  session: G.LayoutSession,
  explorer: ReturnType<typeof import("./explorer.ts").explorer> | null,
  remove = false,
) {
  const doc = parse(source),
    view = appearance(doc);
  const name = target(group);
  const rule = view.rules.find(
    (r) => r.kind === "positions" && r.target === name,
  );
  if (remove) return rule ? update(doc, view, rule, "") : source;
  if (!session.drawing) return source;
  const saved = new Map<string, Position>(session.positions);
  for (const n of [...session.drawing.clusters, ...session.drawing.nodes]) {
    if (!n.key.startsWith("page:")) saved.set(n.key, n);
  }
  const rows = [["routing", session.routing]];
  const tree = explorer?.graph.tree;
  const snapshot = explorer?.snapshot();
  if (snapshot?.history.length)
    rows.push([
      "ranges",
      [...snapshot.history.slice(1), snapshot.range]
        .map((r) => r.join(":"))
        .join(" "),
    ]);
  if (tree?.open.length) rows.push(["open", tree.open.join(" ")]);
  if (tree?.page) rows.push(["page", String(tree.page)]);
  const round = (n: number) => Number(n.toFixed(3));
  for (const [key, pos] of [...saved].sort(
    (a, b) =>
      a[1].parents.length - b[1].parents.length ||
      a[0].localeCompare(b[0], "en"),
  )) {
    if (key.startsWith("page:")) continue;
    if (pos.site) {
      rows.push([key, required(formatPort(pos.site), "formatPort(pos.site)")]);
      continue;
    }
    if (pos.bends || pos.ports) {
      rows.push([
        key,
        (pos.bends ?? required(pos.ports, "pos.ports"))
          .map(
            (p) =>
              formatPort(p) ??
              round(required(p.x, "p.x")) + ", " + round(required(p.y, "p.y")),
          )
          .join(" | "),
      ]);
      continue;
    }
    const origin = saved.get(pos.parents.at(-1) ?? "");
    const path = [...pos.parents, key].map(external).join("/");
    rows.push([
      path,
      round(required(pos.x, "pos.x") - (origin?.x ?? 0)) +
        ", " +
        round(required(pos.y, "pos.y") - (origin?.y ?? 0)),
    ]);
  }
  const indent =
    doc.lines[rule?.line ?? (view.start ?? -1) + 1]?.match(/^\s+/)?.[0] ??
    "    ";
  const lines = rows.map(
    ([key, value]) =>
      indent + "    " + JSON.stringify(key) + ": " + JSON.stringify(value),
  );
  return update(
    doc,
    view,
    rule,
    name + " as positions {\n" + lines.join(",\n") + "\n" + indent + "}",
  );
}
