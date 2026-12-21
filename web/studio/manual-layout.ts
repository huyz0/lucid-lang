import { atIndex, required } from "./guards.ts";
import type * as T from "./types.ts";
import type * as G from "./geometry.ts";
import type { Position } from "./position-rules.ts";
import { indexSites, paintSites, mountSites } from "./connection-points.ts";
import { hosts, choosePort, portControls } from "./ports.ts";
import { segmentAt, slide, writeSegment } from "./segment-drag.ts";
import { orthogonalize } from "./orthogonal.ts";
import { alignmentTargets, align, drawGuides } from "./alignment.ts";
import { placeHeaders, renderClusters } from "./subgraphs.ts";
import { routePath } from "./diagram.ts";

import {
  transitionKeys,
  insertionIndex,
  bendHandles,
  applyRoutes,
  midpoint,
  leader,
} from "./transition-layout.ts";
import { readPositions } from "./position-rules.ts";
const sessions = new WeakMap<T.Model, Map<string, G.LayoutSession>>();
export function layoutFor(model: T.Model, group: string) {
  if (!sessions.has(model)) sessions.set(model, new Map());
  const layouts = required(sessions.get(model), "sessions.get(model)");
  if (!layouts.has(group)) layouts.set(group, readPositions(model, group));
  return required(layouts.get(group), "layouts.get(group)");
}
function bounds(items: (G.Point & Partial<G.Size>)[], pad = 0) {
  const left = Math.min(...items.map((n) => n.x - (n.width || 0) / 2)) - pad,
    top = Math.min(...items.map((n) => n.y - (n.height || 0) / 2)) - pad,
    right = Math.max(...items.map((n) => n.x + (n.width || 0) / 2)) + pad,
    bottom = Math.max(...items.map((n) => n.y + (n.height || 0) / 2)) + pad;
  return {
    x: (left + right) / 2,
    y: (top + bottom) / 2,
    width: right - left,
    height: bottom - top,
    left,
    top,
  };
}
function overlaps(a: G.Rect, b: G.Rect, gap = 0) {
  return (
    Math.abs(a.x - b.x) < (a.width + b.width) / 2 + gap &&
    Math.abs(a.y - b.y) < (a.height + b.height) / 2 + gap
  );
}
function translate(n: G.Box, dx: number, dy: number) {
  n.x += dx;
  n.y += dy;
  n.children?.forEach((child) => {
    translate(child, dx, dy);
  });
}
// Manual positions are in graph coordinates. A collapsed group and its
// expanded frame share a key. Hidden descendants retain their ancestry.
export function positionGraph(
  base: G.Base,
  graph: T.Graph,
  session: G.LayoutSession,
  positions = session.positions,
) {
  const nodes: G.Box[] = base.nodes.map((n, i) => {
    const s = atIndex(graph.states, i);
    const key =
      s.page != null
        ? "page:" +
          required(s.start, "range start") +
          ":" +
          required(s.end, "range end")
        : s.id != null && !s.bundle
          ? "state:" + s.id
          : (s.key ??
            ((s.count ?? 1) > 1 || s.bundle
              ? "range:" +
                required(s.start, "range start") +
                ":" +
                required(s.end, "range end")
              : "state:" + (s.id ?? i)));
    return { ...n, key, parents: [], priority: 0 };
  });
  const clusters: (G.Cluster & G.Box)[] = base.clusters.map((c) => ({
    ...c,
    priority: 0,
    children: [],
    parents: [],
  }));
  const owner: G.Box[] = [];
  const roots: G.Box[] = [];
  for (const c of clusters) {
    const parent = owner[atIndex(c.members, 0)];
    (parent?.children ?? roots).push(c);
    if (parent) c.parents = [...parent.parents, parent.key];
    for (const i of c.members) owner[i] = c;
  }
  nodes.forEach((n, i) => {
    const parent = owner[i];
    (parent?.children ?? roots).push(n);
    if (parent) n.parents = [...parent.parents, parent.key];
  });
  const drawing: G.Drawing = {
    siteBoxes: new Map(),
    ...base,
    nodes,
    clusters,
    keys: transitionKeys(nodes, graph.edges),
  };
  indexSites(drawing, positions);
  session.drawing = drawing;
  session.base = base;
  const orthogonal = session.routing === "orthogonal";
  if (!positions.size && !orthogonal) return drawing;

  // Pack sibling subtrees independently. New children inherit the offset
  // of the nearest positioned ancestor. Keep the dragged subtree first.
  function arrange(items: G.Box[], dx = 0, dy = 0) {
    for (const item of items) {
      const saved = positions.get(item.key);
      const mx = saved?.x != null ? saved.x - item.x : dx,
        my = saved?.y != null ? saved.y - item.y : dy;
      item.x += mx;
      item.y += my;
      item.priority = saved?.priority ?? 0;
      if (item.children) {
        const centers = item.children.map((n) => ({
          x: n.x + mx,
          y: n.y + my,
        }));
        arrange(item.children, mx, my);
        // Preserve Dagre padding when the contents moved as a unit.
        if (
          item.children.some(
            (n, i) =>
              Math.abs(n.x - atIndex(centers, i).x) > 0.01 ||
              Math.abs(n.y - atIndex(centers, i).y) > 0.01,
          )
        ) {
          const box = bounds(item.children, 30);
          item.width = box.width;
          item.height = box.height + 14;
          item.x = box.x;
          item.y = box.y - 7;
        }
        item.priority = Math.max(
          item.priority,
          ...item.children.map((c) => c.priority),
        );
      }
    }
    const placed: G.Box[] = [];
    for (const item of items.slice().sort((a, b) => b.priority - a.priority)) {
      const free = (p: G.Box) =>
        placed.every((b: G.Box) => !overlaps(p, b, 22));
      if (!free(item)) {
        const choices = placed.flatMap((b) =>
          [-1, 1].flatMap((sign) => [
            { ...item, x: b.x + sign * ((item.width + b.width) / 2 + 24) },
            { ...item, y: b.y + sign * ((item.height + b.height) / 2 + 24) },
          ]),
        );
        const distance = (p: G.Point) => Math.hypot(p.x - item.x, p.y - item.y);
        const best = choices
          .filter(free)
          .sort((a, b) => distance(a) - distance(b))[0];
        if (best) translate(item, best.x - item.x, best.y - item.y);
      }
      placed.push(item);
    }
  }
  if (positions.size) arrange(roots);
  drawing.edges = positions.size
    ? routes(base, nodes, graph.edges)
    : base.edges.map((edge) => ({ ...edge }));
  applyRoutes(drawing, graph.edges, positions, port);
  orthogonalize(drawing, graph.edges, positions, orthogonal ? null : crosses);
  placeHeaders(drawing);
  const area = bounds(
    [
      ...roots,
      ...drawing.edges.flatMap((e) => (e.width ? [...e.points, e] : e.points)),
    ],
    28,
  );
  Object.assign(drawing, area);
  return drawing;
}

function port(a: G.Rect, b: G.Point) {
  const dx = b.x - a.x,
    dy = b.y - a.y;
  const k =
    1 /
    Math.max((Math.abs(dx) * 2) / a.width, (Math.abs(dy) * 2) / a.height, 1e-6);
  return { x: a.x + dx * k, y: a.y + dy * k };
}
// Segment vs padded rectangle, clipped on each axis.
function crosses(a: G.Point, b: G.Point, n: G.Rect) {
  let lo = 0,
    hi = 1;
  for (const axis of ["x", "y"] as const) {
    const d = b[axis] - a[axis],
      offset = n[axis] - a[axis],
      r = (axis === "x" ? n.width : n.height) / 2 + 7;
    if (!d) {
      if (Math.abs(offset) >= r) return false;
      continue;
    }
    const t = offset / d,
      s = r / Math.abs(d);
    lo = Math.max(lo, t - s);
    hi = Math.min(hi, t + s);
  }
  return lo < hi;
}
function routes(base: G.Base, nodes: G.Box[], links: G.Link[]) {
  const obstacles: (G.Rect & { points?: G.Point[] })[] = [...nodes];
  const hidesLine = (label: G.Rect) =>
    obstacles.some((n) =>
      n.points?.some(
        (p, j, points) => j && crosses(atIndex(points, j - 1), p, label),
      ),
    );
  const lanes = new Map<string, number>();
  for (const { from, to } of links) {
    const key = Math.min(from, to) + ":" + Math.max(from, to);
    lanes.set(key, (lanes.get(key) || 0) + 1);
  }
  const used = new Map<string, number>();
  return links.map(({ from, to }, i) => {
    const edge = atIndex(base.edges, i),
      a = atIndex(nodes, from),
      b = atIndex(nodes, to);
    const key = Math.min(from, to) + ":" + Math.max(from, to);
    const lane = used.get(key) || 0;
    used.set(key, lane + 1);
    const offset =
      (lane - (required(lanes.get(key), "lanes.get(key)") - 1) / 2) *
      38 *
      (from > to ? -1 : 1);
    const dx = b.x - a.x,
      dy = b.y - a.y,
      d = Math.hypot(dx, dy) || 1;
    const mid = {
      x: a.x + dx / 2 - (dy * offset) / d,
      y: a.y + dy / 2 + (dx * offset) / d,
    };
    // Preserve the original bends of links inside a moved subtree when
    // their full route is still clear of nodes and previous labels.
    const tx = a.x - atIndex(base.nodes, from).x,
      ty = a.y - atIndex(base.nodes, from).y;
    if (
      Math.abs(dx - (atIndex(base.nodes, to).x - atIndex(base.nodes, from).x)) <
        0.01 &&
      Math.abs(dy - (atIndex(base.nodes, to).y - atIndex(base.nodes, from).y)) <
        0.01
    ) {
      const points = edge.points.map((p) => ({ x: p.x + tx, y: p.y + ty }));
      const moved = {
        ...edge,
        points,
        x: edge.x + tx,
        y: edge.y + ty,
      };
      if (
        !(edge.width && hidesLine(moved)) &&
        !obstacles.some(
          (n) =>
            (edge.width && overlaps(moved, n, 6)) ||
            (n !== a &&
              n !== b &&
              points.some(
                (p, j) => j && crosses(atIndex(points, j - 1), p, n),
              )),
        )
      ) {
        if (edge.width) obstacles.push(moved);
        return moved;
      }
    }
    const candidates = [];
    if (from === to) {
      for (const side of [1, -1]) {
        const x =
          a.x + side * (a.width / 2 + 44 + lane * 32 + (edge.width || 0) / 2);
        candidates.push([
          { x, y: a.y - 33 },
          { x, y: a.y + 33 },
        ]);
      }
    } else {
      candidates.push([mid]);
      for (const side of [1, -1]) {
        for (const gap of [36, 92, 180]) {
          const x =
            (a.x + b.x) / 2 +
            side *
              (Math.abs(dx) / 2 +
                Math.max(a.width, b.width) / 2 +
                gap +
                lane * 14);
          const y =
            (a.y + b.y) / 2 +
            side *
              (Math.abs(dy) / 2 +
                Math.max(a.height, b.height) / 2 +
                gap +
                lane * 14);
          if (Math.abs(dy) > 24)
            candidates.push([
              { x, y: a.y },
              { x, y: b.y },
            ]);
          if (Math.abs(dx) > 24)
            candidates.push([
              { x: a.x, y },
              { x: b.x, y },
            ]);
        }
      }
    }
    let best,
      score = Infinity;
    for (const via of candidates) {
      const points = [
        port(a, atIndex(via, 0)),
        ...via,
        port(b, required(via.at(-1), "via.at(-1)")),
      ];
      let cost = 0;
      for (let j = 1; j < points.length; j++) {
        const p = atIndex(points, j - 1),
          q = atIndex(points, j);
        cost += Math.hypot(p.x - q.x, p.y - q.y);
        for (const n of obstacles)
          if (n !== a && n !== b && crosses(p, q, n)) cost += 10000;
      }
      const center =
        via.length === 1
          ? atIndex(via, 0)
          : {
              x: (atIndex(via, 0).x + atIndex(via, 1).x) / 2,
              y: (atIndex(via, 0).y + atIndex(via, 1).y) / 2,
            };
      const label = { ...edge, ...center, points };
      if (edge.width && obstacles.some((n) => overlaps(label, n, 6)))
        cost += 8000;
      if (edge.width && cost < score && hidesLine(label)) cost += 1200;
      if (cost < score) {
        score = cost;
        best = label;
      }
      if (cost < d + 5) break;
    }
    if (!best) return edge;
    if (edge.width) obstacles.push(best);
    return best;
  });
}

function preview(map: SVGSVGElement, drawing: G.Drawing, esc: T.Escape) {
  const move = (el: Element, pos: G.Point) => {
    el.setAttribute("transform", "translate(" + pos.x + " " + pos.y + ")");
  };
  map.querySelectorAll<SVGElement>(".node").forEach((el, i) => {
    move(el, atIndex(drawing.nodes, i));
  });
  map.querySelectorAll<SVGElement>(".edgeTag").forEach((el, i) => {
    move(el, atIndex(drawing.edges, i));
  });
  map.querySelectorAll<SVGElement>("path[data-from]").forEach((el, i) => {
    el.setAttribute("d", routePath(atIndex(drawing.edges, i).points));
  });
  map.querySelectorAll<SVGElement>(".edgeHit").forEach((el, i) => {
    el.setAttribute("d", routePath(atIndex(drawing.edges, i).points));
  });
  map.querySelectorAll<SVGElement>(".edgeLeader").forEach((el, i) => {
    el.setAttribute("d", leader(atIndex(drawing.edges, i)));
  });
  paintSites(
    required(map.querySelector<SVGElement>(".siteLayer"), ".siteLayer"),
    drawing,
  );
  required(
    map.querySelector<HTMLElement>(".bendHandles"),
    ".bendHandles",
  ).innerHTML = bendHandles(drawing.edges);
  map.querySelectorAll<SVGElement>(".cluster").forEach((el) => {
    el.remove();
  });
  required(map.querySelector("defs"), "defs").insertAdjacentHTML(
    "afterend",
    renderClusters(drawing.clusters, esc),
  );
}
function hasDrawing(layout: G.LayoutSession): layout is G.Session {
  return !!layout.base && !!layout.drawing;
}
export function enableDragging(
  scroll: HTMLElement,
  layout: G.LayoutSession,
  graph: T.Graph,
  esc: T.Escape,
  finish: G.Finish,
  snapping: () => boolean,
) {
  const svg = scroll.querySelector<SVGSVGElement>(".map");
  if (!svg || !hasDrawing(layout)) return;
  const map = svg,
    session = layout;
  mountSites(map, session, finish, (positions) => {
    preview(map, positionGraph(session.base, graph, session, positions), esc);
  });
  const controls = portControls(map, session);
  const lines = map.querySelectorAll<SVGElement>("path[data-from]"),
    tags = map.querySelectorAll<SVGElement>(".edgeTag");
  for (const el of map.querySelectorAll<SVGElement>("[data-route]")) {
    const i = Number(el.dataset.route);
    const highlight = (on: boolean) => {
      atIndex(lines, i).classList.toggle("routeHover", on);
      tags[i]?.classList.toggle("routeHover", on);
    };
    el.onmouseenter = () => {
      highlight(true);
    };
    el.onmouseleave = () => {
      highlight(false);
    };
  }
  if (session.routing === "orthogonal") {
    const mark = document.createElementNS("http://www.w3.org/2000/svg", "path");
    mark.setAttribute("class", "segmentHover");
    map.querySelector<HTMLElement>(".edgeHit")?.before(mark);
    for (const el of map.querySelectorAll<SVGElement>("path[data-route]")) {
      el.onpointermove = (e) => {
        if (e.buttons || e.shiftKey) {
          mark.removeAttribute("d");
          el.style.cursor = "";
          return;
        }
        const p = new DOMPoint(e.clientX, e.clientY).matrixTransform(
          required(map.getScreenCTM(), "map.getScreenCTM()").inverse(),
        );
        const segment = segmentAt(
          atIndex(
            session.drawing.edges,
            +required(el.dataset.route, "el.dataset.route"),
          ),
          p,
        );
        if (!segment) return;
        const { a, b, cursor } = segment;
        el.style.cursor = cursor;
        mark.setAttribute("d", "M" + a.x + " " + a.y + " L" + b.x + " " + b.y);
      };
      el.onpointerleave = () => {
        mark.removeAttribute("d");
      };
    }
  }
  const routeKey = (el: SVGElement) =>
    (el.hasAttribute("data-port")
      ? "ports "
      : el.matches(".edgeTag")
        ? "label "
        : "bend ") +
    atIndex(
      session.drawing.keys,
      +required(el.dataset.route, "el.dataset.route"),
    );
  function remove(el: SVGElement) {
    const key = routeKey(el),
      pos = session.positions.get(key);
    if (el.hasAttribute("data-port")) {
      if (!pos?.ports) return;
      const ports = pos.ports.slice();
      ports[+required(el.dataset.port, "el.dataset.port")] = { auto: true };
      if (ports.every((p) => p.auto)) session.positions.delete(key);
      else session.positions.set(key, { parents: [], ports });
    } else {
      if (el.hasAttribute("data-bend") && pos?.bends && pos.bends.length > 1)
        session.positions.set(key, {
          ...pos,
          bends: pos.bends.filter(
            (_, i) => i !== +required(el.dataset.bend, "el.dataset.bend"),
          ),
        });
      else {
        const cleared =
          key.startsWith("bend ") &&
          !el.hasAttribute("data-bend") &&
          session.positions.delete(
            "ports " + atIndex(session.drawing.keys, Number(el.dataset.route)),
          );
        if (!pos && !cleared) return;
        session.positions.delete(key);
      }
    }
    const matrix = required(map.getScreenCTM(), "map.getScreenCTM()");
    finish(matrix.a, matrix, true);
  }
  map.addEventListener("dblclick", (e) => {
    if (!(e.target instanceof Element)) return;

    const el = e.target.closest<SVGElement>("[data-route]");
    if (el) remove(el);
  });
  map.addEventListener("keydown", (e) => {
    if (!(e.target instanceof Element)) return;

    const handle = e.target.closest<SVGElement>("[data-bend],[data-port]");
    if (handle && ["Delete", "Backspace"].includes(e.key)) {
      e.preventDefault();
      remove(handle);
    }
  });
  scroll.addEventListener("pointerdown", (e) => {
    if (!(e.target instanceof Element)) return;

    const target = e.target.closest<SVGElement>(".node,.cluster,[data-route]");
    if (!target || e.button !== 0 || !e.isPrimary) return;
    const start = session.drawing;
    const route = target.dataset.route;
    const key = route != null ? routeKey(target) : null;
    const origin = key
      ? midpoint(start.nodes, atIndex(graph.edges, Number(route)))
      : null;
    const matrix = required(map.getScreenCTM(), "map.getScreenCTM()");
    const pointer = new DOMPoint(e.clientX, e.clientY).matrixTransform(
      matrix.inverse(),
    );
    const endpoint = target.dataset.port;
    const boxes =
      endpoint != null
        ? hosts(start, atIndex(graph.edges, Number(route)), +endpoint)
        : null;
    let chosen: ReturnType<typeof choosePort> | undefined;
    const handle = target.dataset.bend;
    const bending = key?.startsWith("bend ");
    const segment =
      bending &&
      handle == null &&
      session.routing === "orthogonal" &&
      !e.shiftKey
        ? segmentAt(atIndex(start.edges, Number(route)), pointer)
        : null;
    const index = bending
      ? handle != null
        ? +handle
        : insertionIndex(atIndex(start.edges, Number(route)), pointer)
      : null;
    const candidateAnchor =
      handle != null
        ? required(
            atIndex(start.edges, Number(route)).bends,
            "start.edges[Number(route)].bends",
          )[required(index, "index")]
        : target.matches(".edgeTag")
          ? atIndex(start.edges, Number(route))
          : pointer;
    if (!candidateAnchor) return;
    const anchor = candidateAnchor;
    const item = key
      ? null
      : target.matches(".node")
        ? start.nodes[+required(target.dataset.index, "target.dataset.index")]
        : start.clusters.find((c) => c.key === target.dataset.cluster);
    const scale = matrix.a;
    const targets = alignmentTargets(
      start,
      item ?? null,
      route ?? -1,
      handle ?? -1,
    );
    let guides: string[] = [];
    const initial = new Map<string, Position>(session.positions);
    for (const n of [...start.nodes, ...start.clusters]) {
      initial.set(n.key, {
        x: n.x,
        y: n.y,
        parents: n.parents,
        priority: initial.get(n.key)?.priority ?? 1,
      });
    }
    const priority = session.serial + 1;
    let active = false,
      frame = 0,
      positions: G.Positions;
    function update() {
      frame = 0;
      preview(map, positionGraph(session.base, graph, session, positions), esc);
      drawGuides(map, guides);
      if (chosen && endpoint != null) {
        const drawing = session.drawing;
        const box = hosts(
          drawing,
          atIndex(graph.edges, Number(route)),
          +endpoint,
        ).find((b) => b.key === required(chosen, "chosen").box.key);
        if (box) controls.preview(chosen, box);
      }
    }
    function move(event: PointerEvent) {
      if (event.pointerId !== e.pointerId) return;
      const dx = event.clientX - e.clientX,
        dy = event.clientY - e.clientY;
      if (!active) {
        if (
          (segment
            ? Math.abs(segment.axis === "x" ? dx : dy)
            : Math.hypot(dx, dy)) < 4
        )
          return;
        if (segment) scroll.style.cursor = segment.cursor;
        active = true;
        scroll.setPointerCapture(e.pointerId);
        if (!boxes) controls.clear();
        scroll.classList.add("moving");
      }
      const move =
        !segment && snapping() && !event.altKey && (item || bending)
          ? align(item ?? anchor, targets, dx / scale, dy / scale, scale)
          : { x: dx / scale, y: dy / scale, guides: [] };
      guides = move.guides;
      positions = new Map(initial);
      if (boxes && key && endpoint != null) {
        chosen = choosePort(
          boxes,
          { x: pointer.x + move.x, y: pointer.y + move.y },
          scale,
          snapping() && !event.altKey,
        );
        const ports = initial.get(key)?.ports?.slice() ?? [
          { auto: true },
          { auto: true },
        ];
        ports[+endpoint] = chosen.port.ref
          ? { ref: chosen.port.ref }
          : chosen.port;
        positions.set(key, { parents: [], ports });
      } else if (segment && origin) {
        const result = slide(
          segment,
          move,
          scale,
          targets,
          snapping() && !event.altKey,
        );
        guides = result.guides ?? [];
        writeSegment(
          positions,
          atIndex(start.keys, Number(route)),
          result.path,
          origin,
          start.nodes,
          atIndex(graph.edges, Number(route)),
        );
      } else if (key) {
        const point = {
          x: anchor.x - required(origin, "origin").x + move.x,
          y: anchor.y - required(origin, "origin").y + move.y,
        };
        if (bending) {
          const bends = initial.get(key)?.bends?.slice() ?? [];
          bends.splice(required(index, "index"), handle != null ? 1 : 0, point);
          positions.set(key, { parents: [], bends });
        } else positions.set(key, { parents: [], ...point });
      } else
        for (const [key, pos] of initial) {
          if (
            item &&
            pos.x != null &&
            pos.y != null &&
            (key === item.key || pos.parents.includes(item.key))
          )
            positions.set(key, {
              ...pos,
              x: pos.x + move.x,
              y: pos.y + move.y,
              priority,
            });
        }
      if (!frame) frame = requestAnimationFrame(update);
    }
    function end(event: PointerEvent) {
      if (
        event.pointerId !== e.pointerId ||
        (event.type === "lostpointercapture" && event.target !== scroll)
      )
        return;
      for (const type of [
        "pointerup",
        "pointercancel",
        "lostpointercapture",
      ] as const)
        scroll.removeEventListener(type, end);
      scroll.removeEventListener("pointermove", move);
      if (!active) return;
      cancelAnimationFrame(frame);
      scroll.classList.remove("moving");
      scroll.style.cursor = "";
      if (event.type === "pointerup") {
        session.positions = positions;
        session.serial = priority;
        const final = positionGraph(session.base, graph, session);
        for (const c of final.clusters) {
          Object.assign(
            required(positions.get(c.key), "positions.get(c.key)"),
            { x: c.x, y: c.y },
          );
        }
      }
      finish(
        scale,
        required(map.getScreenCTM(), "map.getScreenCTM()"),
        event.type === "pointerup",
      );
    }
    scroll.addEventListener("pointermove", move);
    for (const type of [
      "pointerup",
      "pointercancel",
      "lostpointercapture",
    ] as const)
      scroll.addEventListener(type, end);
    // Capture on the original control until movement exceeds the click threshold.
    (
      e.target.closest<SVGElement>(".clusterHeader") ?? target
    ).setPointerCapture(e.pointerId);
  });
}
