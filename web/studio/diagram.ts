import * as v from "valibot";
import type { Base } from "./geometry.ts";
const point = v.object({ x: v.number(), y: v.number() });
const size = v.object({ width: v.number(), height: v.number() });
const rect = v.object({ ...point.entries, ...size.entries });
const route = v.object({
  ...size.entries,
  x: v.optional(v.number(), 0),
  y: v.optional(v.number(), 0),
  points: v.array(point),
});
type LayoutGraph = Graph<unknown, unknown, unknown>;
import { atIndex, required } from "./guards.ts";
import type { Point } from "./position-rules.ts";
export interface Link {
  from: number;
  to: number;
  unit?: number;
  label?: string;
}
export interface Size {
  width: number;
  height: number;
}
import { Graph, layout } from "@dagrejs/dagre";
export function diagram(
  nodes: Size[],
  edges: Link[],
  builder = false,
  clusters: Omit<
    import("./geometry.ts").Cluster,
    "x" | "y" | "width" | "height"
  >[] = [],
): Base {
  const compound = clusters.length > 0;
  const g = new Graph<unknown, unknown, unknown>({
    multigraph: true,
    compound,
  });
  g.setGraph({
    rankdir: compound || builder || nodes.length <= 3 ? "LR" : "TB",
    marginx: 24,
    marginy: 26,
    nodesep: compound ? 42 : builder ? 54 : 25,
    ranksep: compound ? 68 : builder ? 54 : 38,
    edgesep: compound ? 42 : 24,
  });
  nodes.forEach(({ width, height }, i) =>
    g.setNode(String(i), { width, height }),
  );
  // Rows are in pre-order. The closest expanded ancestor owns each
  // visible leaf, even when two successive levels have identical bounds.
  const owners = new Map<number, string>();
  for (const box of clusters) {
    g.setNode(box.key, {});
    const parent = owners.get(atIndex(box.members, 0));
    if (parent) g.setParent(box.key, parent);
    for (const i of box.members) owners.set(i, box.key);
  }
  for (const [i, parent] of owners) g.setParent(String(i), parent);
  edges.forEach(({ from, to, label }, i) =>
    g.setEdge(
      String(from),
      String(to),
      {
        width: label
          ? builder
            ? label.length * 8 + 61
            : label.length * 7.6 + 20
          : 0,
        height: label ? (builder ? 36 : 26) : 0,
        labelpos: "c",
      },
      String(i),
    ),
  );
  layout(g);
  if (compound) spreadArrows(g);
  return {
    ...v.parse(size, g.graph()),
    clusters: clusters.map((box) => ({
      ...box,
      ...v.parse(rect, g.node(box.key)),
    })),
    nodes: nodes.map((_, i) => v.parse(rect, g.node(String(i)))),
    edges: edges.map(({ from, to }, i) =>
      v.parse(route, g.edge(String(from), String(to), String(i))),
    ),
  };
}
// Fan out arrowheads that would land on the same part of a node.
function spreadArrows(g: LayoutGraph) {
  for (const id of g.nodes()) {
    const node = v.parse(rect, g.node(id));
    const sides = new Map<string, { axis: "x" | "y"; tips: Point[] }>();
    for (const edge of g.inEdges(id) ?? []) {
      const data = g.edge(edge);
      // Keep the original points so adjustments reach Dagre's output.
      if (!v.is(route, data)) throw Error("Invalid Dagre edge");
      const tip = required(data.points.at(-1), "arrow tip");
      const dx = tip.x - node.x,
        dy = tip.y - node.y;
      const horizontal =
        Math.abs(dy) * node.width >= Math.abs(dx) * node.height;
      const axis = horizontal ? "x" : "y";
      const side = axis + Math.sign(horizontal ? dy : dx);
      if (!sides.has(side)) sides.set(side, { axis, tips: [] });
      required(sides.get(side), "sides.get(side)").tips.push(tip);
    }
    for (const { axis, tips } of sides.values()) {
      if (tips.length < 2) continue;
      tips.sort((a, b) => a[axis] - b[axis]);
      if (
        !tips.some((tip, i) => i && tip[axis] - atIndex(tips, i - 1)[axis] < 12)
      )
        continue;
      const span = (axis === "x" ? node.width : node.height) - 18;
      const step = Math.min(20, span / (tips.length - 1));
      tips.forEach((tip, i) => {
        tip[axis] = node[axis] + (i - (tips.length - 1) / 2) * step;
      });
    }
  }
}
export function routePath(points: Point[]) {
  const p = points.map(({ x, y }) => [x, y]);
  const a = required(p.at(-1), "p.at(-1)"),
    b = required(p.at(-2), "p.at(-2)");
  const d =
    Math.hypot(atIndex(a, 0) - atIndex(b, 0), atIndex(a, 1) - atIndex(b, 1)) ||
    1;
  return (
    "M" +
    p.slice(0, -1).join(" L") +
    " L" +
    a.map((x, i) => x + (atIndex(b, i) - x) * Math.min(0.5, 5 / d)).join(",")
  );
}
