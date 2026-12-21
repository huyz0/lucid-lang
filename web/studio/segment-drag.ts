import { atIndex, required } from "./guards.ts";
import type * as G from "./geometry.ts";
import type { Point } from "./position-rules.ts";
import type { SnapTarget } from "./alignment.ts";
import type { Link } from "./diagram.ts";
import { nearest } from "./transition-layout.ts";
import { align } from "./alignment.ts";

function clean(points: Point[]) {
  const result: Point[] = [];
  for (const p of points) {
    while (result.length >= 2) {
      const a = required(result.at(-2), "result.at(-2)"),
        b = required(result.at(-1), "result.at(-1)");
      if ((a.x === b.x && b.x === p.x) || (a.y === b.y && b.y === p.y))
        result.pop();
      else break;
    }
    if (result.at(-1)?.x !== p.x || result.at(-1)?.y !== p.y) result.push(p);
  }
  return result;
}

export function segmentAt(edge: { points: Point[] }, pointer: Point) {
  // Adjacent collinear waypoints form one visible segment.
  const points = clean(edge.points);
  if (points.length < 2) return null;
  const i = nearest(points, pointer).segment;
  const a = atIndex(points, i),
    b = atIndex(points, i + 1);
  const axis: keyof Point = a.x === b.x ? "x" : "y";
  return {
    points,
    i,
    a,
    b,
    axis,
    cursor: axis === "x" ? "ew-resize" : "ns-resize",
  };
}

export function slide(
  segment: NonNullable<ReturnType<typeof segmentAt>>,
  delta: Point & { guides?: string[] },
  scale: number,
  targets: SnapTarget[],
  snap: boolean,
) {
  const { points, i, a, b, axis } = segment;
  const along = axis === "x" ? "y" : "x";
  const next = points[i + 2],
    prev = points[i - 1];
  const anchor = { x: (a.x + b.x) / 2, y: (a.y + b.y) / 2 };
  // Only guide movement across the segment. Include adjacent parallel
  // runs so snapping them together can remove a pair of corners.
  const guides = snap
    ? align(anchor, [...points, ...targets], delta.x, delta.y, scale, axis)
    : delta;
  const requested = a[axis] + guides[axis];
  // Restore exact equality after zoom conversion so aligned corners merge.
  const aligned = points.find((p) => Math.abs(p[axis] - requested) < 0.003);
  let value = aligned?.[axis] ?? requested;
  // Do not invert an arrowhead or push its final leg through the node.
  for (const port of [i === 1 && prev, i === points.length - 3 && next]) {
    if (!port) continue;
    const sign = Math.sign(a[axis] - port[axis]);
    const gap = Math.min(10, Math.abs(a[axis] - port[axis]));
    if (sign * (value - port[axis]) < gap) value = port[axis] + sign * gap;
  }
  const run = points.slice(0, i);
  const inset = Math.min(20, Math.abs(a[along] - b[along]) / 3);
  const offset = Math.sign(b[along] - a[along]) * inset;
  // An endpoint stays fixed. Split off a short lead and join it to the
  // translated segment with a perpendicular connector.
  const first = prev ? a : { ...a, [along]: a[along] + offset };
  const last = next ? b : { ...b, [along]: b[along] - offset };
  if (!prev) run.push(a, first);
  run.push({ ...first, [axis]: value }, { ...last, [axis]: value });
  if (!next) run.push(last, b);
  run.push(...points.slice(i + 2));
  const path = clean(run);
  return {
    path: path.length >= 2 ? path : points,
    guides: Math.abs(value - requested) < 0.003 ? guides.guides : [],
  };
}

export function writeSegment(
  positions: G.Positions,
  id: string,
  path: Point[],
  origin: Point,
  nodes: Point[],
  link: Link,
) {
  const relative = (p: Point, c: Point) => ({ x: p.x - c.x, y: p.y - c.y });
  const bends = path.slice(1, -1).map((p) => relative(p, origin));
  if (bends.length) positions.set("bend " + id, { parents: [], bends });
  else positions.delete("bend " + id);
  positions.set("ports " + id, {
    parents: [],
    ports: [
      relative(atIndex(path, 0), atIndex(nodes, link.from)),
      relative(required(path.at(-1), "path.at(-1)"), atIndex(nodes, link.to)),
    ].map((p, i) => {
      const saved = positions.get("ports " + id)?.ports?.[i];
      return saved?.side || saved?.ref ? saved : p;
    }),
  });
}
