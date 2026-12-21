import { atIndex, required } from "./guards.ts";
import type * as G from "./geometry.ts";
import type { Link, Size } from "./diagram.ts";
import type { Point } from "./position-rules.ts";
import { external } from "./position-rules.ts";

// Projection indices change with filtering and expansion. Distinguish
// parallel actions and repeated instances using the directed endpoints.
export function transitionKeys(nodes: { key: string }[], edges: Link[]) {
  const counts = new Map<string, number>();
  return edges.map(({ from, to, unit }) => {
    const pair =
      external(atIndex(nodes, from).key) +
      ">" +
      external(atIndex(nodes, to).key) +
      ":" +
      (unit ?? 0);
    const n = counts.get(pair) ?? 0;
    counts.set(pair, n + 1);
    return pair + ":" + n;
  });
}
export function midpoint(nodes: Point[], { from, to }: Link) {
  return {
    x: (atIndex(nodes, from).x + atIndex(nodes, to).x) / 2,
    y: (atIndex(nodes, from).y + atIndex(nodes, to).y) / 2,
  };
}

// Keep the waypoint outside its own endpoints so the arrow always has
// room to meet the node perimeter.
function outside(point: Point, node: Point & Size) {
  const dx = point.x - node.x,
    dy = point.y - node.y;
  const w = node.width / 2 + 16,
    h = node.height / 2 + 16;
  if (Math.abs(dx) >= w || Math.abs(dy) >= h) return point;
  return w - Math.abs(dx) < h - Math.abs(dy)
    ? { x: node.x + (dx < 0 ? -w : w), y: point.y }
    : { x: point.x, y: node.y + (dy < 0 ? -h : h) };
}
export function applyRoutes(
  drawing: G.Drawing,
  links: Link[],
  positions: G.Positions,
  port: (a: G.Rect, b: Point) => Point,
) {
  const { nodes, edges, keys } = drawing;
  for (const [i, link] of links.entries()) {
    const bend = positions.get("bend " + atIndex(keys, i));
    const tag = positions.get("label " + atIndex(keys, i));
    if (!bend && !tag) continue;
    const origin = midpoint(nodes, link),
      a = atIndex(nodes, link.from),
      b = atIndex(nodes, link.to);
    const edge = atIndex(edges, i);
    if (bend?.bends) {
      const bends = (edge.bends = bend.bends.map(({ x, y }) =>
        outside(outside({ x: origin.x + x, y: origin.y + y }, a), b),
      ));
      const p = atIndex(bends, 0);
      if (a === b && bends.length === 1) {
        // Approach a loop from opposite sides of the dragged point.
        const dx = p.x - a.x,
          dy = p.y - a.y,
          k = 30 / Math.hypot(dx, dy);
        const v = { x: p.x - dy * k, y: p.y + dx * k },
          w = { x: p.x + dy * k, y: p.y - dx * k };
        edge.points = [port(a, v), v, p, w, port(a, w)];
      } else
        edge.points = [
          port(a, p),
          ...bends,
          port(b, required(bends.at(-1), "bends.at(-1)")),
        ];
      if (edge.width && !tag) {
        // Prefer a segment long enough for the label, leaving bend handles free.
        let score = -Infinity;
        for (let j = 1; j < edge.points.length; j++) {
          const u = atIndex(edge.points, j - 1),
            v = atIndex(edge.points, j);
          const room = Math.max(
            (Math.abs(v.x - u.x) - edge.width) / 2,
            (Math.abs(v.y - u.y) - 26) / 2,
          );
          if (room > score) {
            score = room;
            edge.x = (u.x + v.x) / 2;
            edge.y = (u.y + v.y) / 2;
          }
        }
        if (bends.length === 1 || score < 10) {
          edge.x = p.x;
          edge.y = p.y + (p.y < origin.y ? -26 : 26);
        }
      }
    }
    if (tag && edge.width) {
      edge.x = origin.x + required(tag.x, "tag.x");
      edge.y = origin.y + required(tag.y, "tag.y");
    }
  }
}

export function nearest(points: Point[], { x, y }: Point) {
  let distance = Infinity,
    closest: (Point & { segment: number }) | undefined;
  for (let i = 1; i < points.length; i++) {
    const a = atIndex(points, i - 1),
      b = atIndex(points, i),
      dx = b.x - a.x,
      dy = b.y - a.y;
    const t = Math.min(
      1,
      Math.max(0, ((x - a.x) * dx + (y - a.y) * dy) / (dx * dx + dy * dy || 1)),
    );
    const px = a.x + t * dx,
      py = a.y + t * dy,
      d = Math.hypot(x - px, y - py);
    if (d < distance) {
      distance = d;
      closest = { x: px, y: py, segment: i - 1 };
    }
  }
  if (!closest) throw new Error("A route requires two points");
  return closest;
}

// Insert in path order, including the extra shoulders of a single-point loop.
export function insertionIndex(edge: G.Edge, point: Point) {
  if (!edge.bends) return 0;
  const index = nearest(edge.points, point).segment;
  if (edge.sections) return atIndex(edge.sections, index);
  return edge.bends.length === 1 && edge.points.length === 5
    ? Math.floor(index / 2)
    : index;
}

export function bendHandles(edges: G.Edge[]) {
  return edges
    .map(
      ({ bends }, route) =>
        bends
          ?.map(
            ({ x, y }, i) =>
              `<g class="bendHandle" transform="translate(${x} ${y})" data-route="${route}" data-bend="${i}" tabindex="0" aria-label="Bend ${i + 1} of ${bends.length} on transition ${route + 1}. Press Delete to remove."><title>Drag bend · Double-click or press Delete to remove</title><circle r="9" fill="transparent"/><circle class="bendDot" r="4"/></g>`,
          )
          .join("") ?? "",
    )
    .join("");
}

// A subtle leader connects a detached label to the nearest segment.
export function leader(edge: G.Edge) {
  const { x, y, width, points } = edge;
  const closest = nearest(points, edge);
  if (Math.abs(closest.x - x) < width / 2 + 3 && Math.abs(closest.y - y) < 16)
    return "";
  return "M" + x + " " + y + " L" + closest.x + " " + closest.y;
}
