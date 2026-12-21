import { atIndex, required } from "./guards.ts";
import type * as G from "./geometry.ts";
import { attachment, hosts } from "./ports.ts";
// Keep the side and lane selected by the layout engine, but leave each
// node perpendicular to its border so arrowheads can't point along it.
function terminal(node: G.Rect, p: G.Point) {
  const x = p.x - node.x,
    y = p.y - node.y;
  if (Math.abs(x) * node.height >= Math.abs(y) * node.width) {
    const side = x < 0 ? -1 : 1;
    return {
      x: node.x + (side * node.width) / 2,
      y:
        node.y +
        Math.max(8 - node.height / 2, Math.min(node.height / 2 - 8, y)),
      dx: side,
      dy: 0,
    };
  }
  const side = y < 0 ? -1 : 1;
  return {
    x: node.x + Math.max(8 - node.width / 2, Math.min(node.width / 2 - 8, x)),
    y: node.y + (side * node.height) / 2,
    dx: 0,
    dy: side,
  };
}
const lead = (t: G.Terminal) => ({ x: t.x + 12 * t.dx, y: t.y + 12 * t.dy });
const dist = (a: G.Point, b: G.Point) =>
  Math.abs(a.x - b.x) + Math.abs(a.y - b.y);
const axis = (a: G.Point, b: G.Point) => (a.x === b.x ? "y" : "x");
function intersects(a: G.Point, b: G.Point, box: G.Rect) {
  return (
    Math.min(a.x, b.x) < box.x + box.width / 2 + 3 &&
    Math.max(a.x, b.x) > box.x - box.width / 2 - 3 &&
    Math.min(a.y, b.y) < box.y + box.height / 2 + 3 &&
    Math.max(a.y, b.y) > box.y - box.height / 2 - 3
  );
}
function track(a: G.Point, b: G.Point) {
  return a.x === b.x ? "x" + a.x : "y" + a.y;
}
function cornerCost(a: G.Point | undefined, b: G.Point, c: G.Point | null) {
  if (!a || !c) return 0;
  if (axis(a, b) !== axis(b, c)) return 12;
  return (b.x - a.x) * (c.x - b.x) + (b.y - a.y) * (c.y - b.y) < 0 ? 3000 : 0;
}

// Evaluate short elbows and doglegs, including the original layout lane.
// Bound the candidate count to keep dragging responsive on dense graphs.
function section(
  a: G.Point,
  b: G.Point,
  prev: G.Point | undefined,
  next: G.Point | null,
  via: G.Point | null,
  boxes: G.Rect[],
  tracks: Map<string, [number, number][]>,
) {
  if (!dist(a, b)) return [];
  let best = [b],
    score = Infinity;
  function offer(...middle: G.Point[]) {
    const pts = [a, ...middle, b].filter(
      (p, i, list) => !i || dist(p, atIndex(list, i - 1)) > 0,
    );
    let cost = 0;
    for (let i = 1; i < pts.length; i++) {
      const p = atIndex(pts, i - 1),
        q = atIndex(pts, i);
      cost += dist(p, q) + cornerCost(pts[i - 2] ?? prev, p, q);
      if (cost >= score) return;
      for (const box of boxes) if (intersects(p, q, box)) cost += 10000;
      const k = axis(p, q);
      for (const [lo, hi] of tracks.get(track(p, q)) ?? []) {
        const overlap =
          Math.min(hi, Math.max(p[k], q[k])) -
          Math.max(lo, Math.min(p[k], q[k]));
        if (overlap > 1) cost += 60 + overlap;
      }
    }
    cost += cornerCost(pts.at(-2), b, next);
    if (cost < score) {
      score = cost;
      best = pts.slice(1);
    }
  }
  const column = (x: number) => {
    offer({ x, y: a.y }, { x, y: b.y });
  };
  const row = (y: number) => {
    offer({ x: a.x, y }, { x: b.x, y });
  };
  if (via) {
    column(via.x);
    row(via.y);
  }
  offer({ x: a.x, y: b.y });
  offer({ x: b.x, y: a.y });
  column((a.x + b.x) / 2);
  row((a.y + b.y) / 2);
  if (score >= dist(a, b) + 55) {
    for (const sign of [-1, 1]) {
      const extreme = sign === 1 ? Math.max : Math.min;
      column(extreme(a.x, b.x) + sign * 40);
      row(extreme(a.y, b.y) + sign * 40);
    }
    if (score >= 10000) {
      for (const n of boxes) {
        if (!intersects(a, b, n)) continue;
        for (const side of [-1, 1]) {
          column(n.x + side * (n.width / 2 + 12));
          row(n.y + side * (n.height / 2 + 12));
        }
      }
    }
  }
  return best;
}

function placeLabel(edge: G.Edge, boxes: G.Rect[]) {
  let best = Infinity;
  const previous = { x: edge.x, y: edge.y };
  for (let j = 1; j < edge.points.length; j++) {
    const a = atIndex(edge.points, j - 1),
      b = atIndex(edge.points, j),
      k = axis(a, b);
    const size = k === "x" ? edge.width : edge.height;
    const center = { x: (a.x + b.x) / 2, y: (a.y + b.y) / 2 };
    let cost =
      Math.max(0, size + 18 - dist(a, b)) * 10 + dist(previous, center) * 0.1;
    for (const box of boxes)
      if (
        Math.abs(center.x - box.x) < (edge.width + box.width) / 2 + 5 &&
        Math.abs(center.y - box.y) < (edge.height + box.height) / 2 + 5
      )
        cost += 10000;
    if (cost < best) {
      best = cost;
      Object.assign(edge, center);
    }
  }
  if (best >= 10000) Object.assign(edge, previous);
}

// Segment edits store corners with the normal bend list and keep the
// endpoint attachment offsets relative to each node. Ignore subpixel
// differences caused by rounding the saved positions to three decimals.
function fixedRoute(
  start: G.Terminal,
  end: G.Terminal,
  stored: G.Point[] | undefined,
  a: G.Point,
  b: G.Point,
) {
  const corners = (stored ?? []).map((p) => ({
    x: p.x + (a.x + b.x) / 2,
    y: p.y + (a.y + b.y) / 2,
  }));
  const points = [start, ...corners, end];
  for (let i = 1; i < points.length; i++) {
    const p = atIndex(points, i - 1),
      q = atIndex(points, i);
    const k =
      Math.abs(p.x - q.x) < 0.003
        ? "x"
        : Math.abs(p.y - q.y) < 0.003
          ? "y"
          : null;
    if (!k || dist(p, q) < 0.003) return;
    if (q === end) p[k] = q[k];
    else q[k] = p[k];
  }
  const outward = (p: G.Terminal, q: G.Point) =>
    (q.x - p.x) * p.dx + (q.y - p.y) * p.dy > 0;
  if (
    !outward(start, atIndex(points, 1)) ||
    !outward(end, required(points.at(-2), "points.at(-2)"))
  )
    return;
  return points;
}

// For direct routes keep explicit bends and only the intermediate turns
// needed to clear obstacles or exit a pinned side safely.
function terminalPoint(p: G.Point): p is G.Terminal {
  return (
    "dx" in p &&
    typeof p.dx === "number" &&
    "dy" in p &&
    typeof p.dy === "number"
  );
}
function straighten(
  edge: G.Edge,
  source: G.Box,
  target: G.Box,
  obstacles: G.Rect[],
  crosses: G.Crosses,
) {
  const { points, sections = [] } = edge;
  const path = [atIndex(points, 0)],
    parts = [];
  for (let i = 0; i < points.length - 1;) {
    let end = i + 1;
    while (
      end < sections.length &&
      atIndex(sections, end) === atIndex(sections, i)
    )
      end++;
    const a = atIndex(points, i);
    for (; end > i + 1; end--) {
      const b = atIndex(points, end);
      if (
        i === 0 &&
        terminalPoint(a) &&
        (b.x - a.x) * a.dx + (b.y - a.y) * a.dy <= 0
      )
        continue;
      if (
        end === points.length - 1 &&
        terminalPoint(b) &&
        (a.x - b.x) * b.dx + (a.y - b.y) * b.dy <= 0
      )
        continue;
      if (
        !obstacles.some(
          (n) =>
            !(i === 0 && n === source) &&
            !(end === points.length - 1 && n === target) &&
            crosses(a, b, n),
        )
      )
        break;
    }
    path.push(atIndex(points, end));
    parts.push(atIndex(sections, i));
    i = end;
  }
  edge.points = path;
  edge.sections = parts;
}
export function orthogonalize(
  drawing: G.Drawing,
  links: G.Link[],
  positions: G.Positions,
  directCrosses: G.Crosses | null,
) {
  const { nodes, edges, keys } = drawing;
  const boxes: G.Rect[] = [...nodes],
    tracks = new Map<string, [number, number][]>(),
    loops = new Map<string, number>();
  for (const [i, edge] of edges.entries()) {
    const { from, to } = atIndex(links, i),
      old = edge.points;
    const ports = positions
      .get("ports " + atIndex(keys, i))
      ?.ports?.map((port, n) => {
        if (!port.ref) return port;
        for (const box of hosts(drawing, atIndex(links, i), n)) {
          const site = box.sites?.find((s) => s.ref === port.ref);
          if (site)
            return { ...site, ...(box.members ? { group: box.key } : {}) };
        }
        return { auto: true };
      });
    if (directCrosses && !ports) continue;
    const host = (n: number) =>
      ports?.[n]?.group
        ? hosts(drawing, atIndex(links, i), n).find(
            (c) => c.key === atIndex(ports, n).group,
          )
        : null;
    const source = host(0) ?? atIndex(nodes, from),
      target = host(1) ?? atIndex(nodes, to);
    const obstacles =
      source === atIndex(nodes, from) && target === atIndex(nodes, to)
        ? boxes
        : [...boxes, ...[source, target].filter((n) => n.members)];
    const at = (node: G.Box, p: G.Point, offset: G.Port | undefined) =>
      offset?.side
        ? attachment(node, offset)
        : terminal(
            node,
            offset && offset.x != null && offset.y != null
              ? { x: node.x + offset.x, y: node.y + offset.y }
              : p,
          );
    let start = at(source, atIndex(old, 0), ports?.[0]),
      end = at(target, required(old.at(-1), "old.at(-1)"), ports?.[1]);
    if (from === to && ports && dist(start, end) < 9) {
      const shift = atIndex(ports, 0).auto ? start : end;
      const k = shift.dx ? "y" : "x";
      shift[k] += shift[k] >= source[k] ? -10 : 10;
    }
    const fixed =
      ports &&
      fixedRoute(
        start,
        end,
        positions.get("bend " + atIndex(keys, i))?.bends,
        atIndex(nodes, from),
        atIndex(nodes, to),
      );
    const bends = edge.bends ?? [];
    let loop;
    if (!fixed && !ports && from === to && bends.length <= 1) {
      // Route each loop out to its own lane instead of short-cutting the
      // gap between the two ports. A manual point replaces that lane.
      const node = atIndex(nodes, from),
        p = bends[0] ?? atIndex(old, Math.floor(old.length / 2));
      const dx = p.x - node.x,
        dy = p.y - node.y;
      const vertical =
        Math.abs(dy) - node.height / 2 >= Math.abs(dx) - node.width / 2;
      const sign = Math.sign(vertical ? dy : dx) || 1;
      const lane = from + ":" + (vertical ? "y" : "x") + sign;
      const rank = loops.get(lane) ?? 0;
      loops.set(lane, rank + 1);
      const spread = Math.min(
        10 + rank * 10,
        (vertical ? node.width : node.height) / 2 - 6,
      );
      const x = node.x + (vertical ? 0 : (sign * node.width) / 2);
      const y = node.y + (vertical ? (sign * node.height) / 2 : 0);
      const at = (delta: number) => ({
        x: x + (vertical ? delta : 0),
        y: y + (vertical ? 0 : delta),
        dx: vertical ? 0 : sign,
        dy: vertical ? sign : 0,
      });
      start = at(-spread);
      end = at(spread);
      const far =
        sign * Math.max(36 + rank * 40, Math.abs(vertical ? p.y - y : p.x - x));
      loop = [start, end].map((t) =>
        vertical
          ? { x: t.x, y: bends.length ? p.y : y + far }
          : { x: bends.length ? p.x : x + far, y: t.y },
      );
      if (bends.length && Math.abs(vertical ? dx : dy) > spread) {
        // Return along a separate lane for an off-center waypoint.
        if ((vertical ? dx : dy) < 0) {
          [start, end] = [end, start];
          loop.reverse();
        }
        loop[1] = vertical
          ? { x: p.x, y: y + sign * 8 }
          : { x: x + sign * 8, y: p.y };
      }
    }
    const points: G.Point[] = [start],
      sections: number[] = [];
    // Automatic elbows are disposable. Each segment remembers which
    // interval between authored bends owns it for drag-to-insert.
    function append(p: G.Point, index: number) {
      const last = required(points.at(-1), "points.at(-1)"),
        prev = points.at(-2);
      if (!dist(last, p)) return;
      if (
        prev &&
        sections.at(-1) === index &&
        axis(prev, last) === axis(last, p) &&
        cornerCost(prev, last, p) === 0
      )
        points[points.length - 1] = p;
      else {
        points.push(p);
        sections.push(index);
      }
    }
    if (fixed) {
      points[0] = atIndex(fixed, 0);
      // fixedRoute preserves the original terminal at the end.
      edge.bends = fixed.slice(1, -1);
      for (let j = 1; j < fixed.length - 1; j++)
        append(atIndex(fixed, j), j - 1);
    } else if (loop) {
      append(atIndex(loop, 0), 0);
      if (bends.length) append(atIndex(bends, 0), 0);
      append(atIndex(loop, 1), bends.length);
      if (atIndex(loop, 1).x !== end.x && atIndex(loop, 1).y !== end.y)
        append(
          end.dy
            ? { x: end.x, y: atIndex(loop, 1).y }
            : { x: atIndex(loop, 1).x, y: end.y },
          bends.length,
        );
    } else {
      const stub = (p: G.Terminal) =>
        from === to && !bends.length
          ? { x: p.x + p.dx * 36, y: p.y + p.dy * 36 }
          : lead(p);
      const stops = [stub(start), ...bends, stub(end)];
      append(atIndex(stops, 0), 0);
      for (let j = 1; j < stops.length; j++) {
        const via = bends.length
          ? null
          : atIndex(old, Math.floor(old.length / 2));
        const path = section(
          atIndex(stops, j - 1),
          atIndex(stops, j),
          points.at(-2),
          j === stops.length - 1 ? end : null,
          via,
          obstacles,
          tracks,
        );
        for (const p of path) append(p, j - 1);
      }
    }
    append(end, bends.length);
    for (let j = 1; j < points.length; j++) {
      const a = atIndex(points, j - 1),
        b = atIndex(points, j),
        id = track(a, b),
        k = axis(a, b);
      if (!tracks.has(id)) tracks.set(id, []);
      required(tracks.get(id), "tracks.get(id)").push([
        Math.min(a[k], b[k]),
        Math.max(a[k], b[k]),
      ]);
    }
    edge.points = points;
    edge.sections = sections;
    if (directCrosses)
      straighten(edge, source, target, obstacles, directCrosses);
    if (edge.width) {
      if (!positions.has("label " + atIndex(keys, i))) placeLabel(edge, boxes);
      boxes.push(edge);
    }
  }
}
