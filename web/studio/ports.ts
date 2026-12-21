import { atIndex, required } from "./guards.ts";
import type * as G from "./geometry.ts";
export const pointId = /^(?:S\d+|R\d+:\d+|G\d+:\d+:\d+)\.[a-zA-Z_]\w*$/;
const sides = ["top", "right", "bottom", "left"];
export function parsePort(text: string) {
  const value = text.trim();
  if (pointId.test(value)) return { ref: value };
  if (value === "auto") return { auto: true };
  const match =
    /^(?:G(\d+:\d+:\d+)@)?(top|right|bottom|left)\s+(\d+(?:\.\d+)?)%$/.exec(
      value,
    );
  if (match && Number(match[3]) <= 100)
    return {
      ...(match[1] ? { group: match[1] } : {}),
      side: atIndex(match, 2),
      percent: Number(match[3]),
    };
}
export function formatPort(p: G.Port) {
  if (p.ref) return p.ref;
  if (p.auto) return "auto";
  if (p.side && p.percent != null)
    return (
      (p.group ? "G" + p.group + "@" : "") + p.side + " " + p.percent + "%"
    );
}

// Attach only to frames that separate the endpoints of the original link.
export function hosts(drawing: G.Drawing, link: G.Link, index: number) {
  const node = atIndex(drawing.nodes, index ? link.to : link.from);
  const other = atIndex(drawing.nodes, index ? link.from : link.to);
  return [
    node,
    ...drawing.clusters.filter(
      (c) => node.parents.includes(c.key) && !other.parents.includes(c.key),
    ),
  ];
}

function sideInfo(node: G.Box, side: string) {
  const horizontal = side === "top" || side === "bottom";
  const length = horizontal ? node.width : node.height;
  const margin = node.members ? 15 : 9;
  return {
    horizontal,
    length,
    margin,
    axis: horizontal ? ("x" as const) : ("y" as const),
  };
}
export function attachment(node: G.Box, { side, percent }: G.Port) {
  const { horizontal, length, margin } = sideInfo(node, side ?? "");
  const shift =
    Math.max(
      margin,
      Math.min(length - margin, (length * (percent ?? 50)) / 100),
    ) -
    length / 2;
  const dx = horizontal ? 0 : side === "right" ? 1 : -1,
    dy = horizontal ? (side === "bottom" ? 1 : -1) : 0;
  return {
    x: node.x + (horizontal ? shift : (dx * node.width) / 2),
    y: node.y + (horizontal ? (dy * node.height) / 2 : shift),
    dx,
    dy,
  };
}
export function choosePort(
  boxes: G.Box[],
  pointer: G.Point,
  scale: number,
  snap: boolean,
) {
  let best = Infinity,
    selected: { box: G.Box; port: G.Port; snapped: boolean } | undefined;
  const targets: (G.Point & { custom?: boolean })[] = [];
  for (const box of boxes) {
    for (const side of sides) {
      const { axis, length, margin } = sideInfo(box, side);
      const raw = pointer[axis] - box[axis] + length / 2;
      const offset = Math.max(margin, Math.min(length - margin, raw));
      const group = box.members ? box.key : undefined;
      const candidate = {
        side,
        ...(group ? { group } : {}),
        percent: Math.round((offset * 100000) / length) / 1000,
      };
      const p = attachment(box, candidate);
      const distance = Math.hypot(pointer.x - p.x, pointer.y - p.y);
      const points = [25, 50, 75].map((percent) => {
        const port = { side, ...(group ? { group } : {}), percent };
        return { port, ...attachment(box, port) };
      });
      if (snap) targets.push(...points);
      if (distance >= best) continue;
      best = distance;
      const closest = atIndex(
        points.sort(
          (a, b) => Math.abs(a[axis] - p[axis]) - Math.abs(b[axis] - p[axis]),
        ),
        0,
      );
      const snapped = snap && Math.abs(closest[axis] - p[axis]) * scale <= 9;
      selected = { box, port: snapped ? closest.port : candidate, snapped };
    }
  }
  // Named sites take precedence over nearby built-in quarter marks.
  if (snap) {
    let nearest = 9;
    for (const box of boxes)
      for (const point of box.sites ?? []) {
        const pos = attachment(box, point);
        targets.push({ ...pos, custom: true });
        const distance =
          Math.hypot(pointer.x - pos.x, pointer.y - pos.y) * scale;
        if (distance <= nearest) {
          nearest = distance;
          selected = { box, port: point, snapped: true };
        }
      }
  }
  if (!selected) throw new Error("Cannot attach a transition without a host");
  return { ...selected, targets };
}

export function portControls(map: SVGSVGElement, session: G.Session) {
  const layer = document.createElementNS("http://www.w3.org/2000/svg", "g");
  layer.classList.add("portControls");
  map.append(layer);
  let current: number | null, pinned: number | null;
  function show(i: number | null) {
    if (current === i) return;
    current = i;
    layer.replaceChildren();
    if (i == null) return;
    const edge = atIndex(session.drawing.edges, i);
    [
      atIndex(edge.points, 0),
      required(edge.points.at(-1), "edge.points.at(-1)"),
    ].forEach((p, end) => {
      const title =
        (end ? "Target" : "Source") +
        " attachment · Drag to move · Double-click to reset";
      layer.insertAdjacentHTML(
        "beforeend",
        '<g class="portHandle" data-route="' +
          i +
          '" data-port="' +
          end +
          '" transform="translate(' +
          p.x +
          " " +
          p.y +
          ')" tabindex="0" aria-label="' +
          title +
          '"><title>' +
          title +
          '</title><circle r="8" fill="transparent"/><circle class="socket" r="4.5"/></g>',
      );
    });
  }
  map.addEventListener("pointerover", (e) => {
    if (!(e.target instanceof Element)) return;

    if (e.buttons || pinned != null) return;
    const route = e.target.closest<SVGElement>("[data-route]");
    if (route) show(Number(route.dataset.route));
    else if (!e.target.closest<SVGElement>(".node,.cluster")) show(null);
  });
  map.addEventListener("click", (e) => {
    if (!(e.target instanceof Element)) return;

    if (e.target.closest<SVGElement>("[data-port],[data-bend]")) return;
    const route = e.target.closest<SVGElement>("[data-route]")?.dataset.route;
    pinned = route == null || Number(route) === pinned ? null : Number(route);
    show(pinned);
  });
  map.addEventListener("pointerleave", (e) => {
    if (!e.buttons && pinned == null) show(null);
  });
  return {
    clear: () => {
      show(null);
    },
    preview(
      { port, targets, snapped }: ReturnType<typeof choosePort>,
      box: G.Box,
    ) {
      current = null;
      const p = attachment(box, port);
      const dot = (p: G.Point, kind: string, r: number) =>
        '<g transform="translate(' +
        p.x +
        " " +
        p.y +
        ')"><circle class="' +
        kind +
        '" r="' +
        r +
        '"/></g>';
      layer.innerHTML =
        '<rect class="portBoundary" x="' +
        (box.x - box.width / 2) +
        '" y="' +
        (box.y - box.height / 2) +
        '" width="' +
        box.width +
        '" height="' +
        box.height +
        '" rx="11"/>' +
        targets
          .filter((t) => !t.custom)
          .map((t) => dot(t, "socket", 3))
          .join("") +
        dot(p, snapped ? "portSnap" : "socket", 5);
    },
  };
}
