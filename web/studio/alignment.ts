import type { Point } from "./position-rules.ts";
import type { Size } from "./diagram.ts";
export type SnapTarget = Point & Partial<Size>;
type Box = SnapTarget & { key: string; parents: string[] };
// Use screen pixels for the snap radius. Snapshot the targets on pointer
// down so packing adjacent groups can't pull the drag from one guide to another.
export function alignmentTargets(
  drawing: { nodes: Box[]; clusters: Box[]; edges: { bends?: Point[] }[] },
  item: Box | null,
  route: string | number,
  handle: string | number,
) {
  const boxes = [...drawing.nodes, ...drawing.clusters].filter(
    (n) =>
      !item ||
      (n !== item &&
        !item.parents.includes(n.key) &&
        !n.parents.includes(item.key)),
  );
  const points: Point[] = [];
  for (const [i, edge] of drawing.edges.entries()) {
    if (!edge.bends) continue;
    for (const [j, p] of edge.bends.entries()) {
      if (i === Number(route) && j === Number(handle)) continue;
      points.push(p);
    }
  }
  return [...boxes, ...points];
}

export function align(
  drag: SnapTarget,
  targets: SnapTarget[],
  dx: number,
  dy: number,
  scale: number,
  onlyAxis?: keyof Point,
) {
  const guides = [];
  const move = { x: dx, y: dy };
  const axes: (keyof Point)[] = onlyAxis ? [onlyAxis] : ["x", "y"];
  for (const k of axes) {
    const size = k === "x" ? "width" : "height",
      other = k === "x" ? "y" : "x";
    let best = 5.5,
      match;
    for (const target of targets) {
      for (const side of target[size] ? [0, -0.5, 0.5] : [0]) {
        const dest = target[k] + side * (target[size] ?? 0);
        const delta = dest - (drag[k] + move[k] + side * (drag[size] ?? 0));
        const error = Math.abs(delta) * scale;
        if (error < best) {
          best = error;
          match = { delta, dest, target };
        }
      }
    }
    if (match) {
      move[k] += match.delta;
      const from = drag[other] + move[other],
        to = match.target[other],
        pad = 20 / scale;
      const low = Math.min(from, to) - pad,
        high = Math.max(from, to) + pad;
      guides.push(
        k === "x"
          ? "M" + match.dest + " " + low + " V" + high
          : "M" + low + " " + match.dest + " H" + high,
      );
    }
  }
  return { ...move, guides };
}
export function drawGuides(map: SVGSVGElement, guides: string[]) {
  map.querySelector<HTMLElement>(".alignmentGuides")?.remove();
  if (!guides.length) return;
  const path = document.createElementNS("http://www.w3.org/2000/svg", "path");
  path.setAttribute("class", "alignmentGuides");
  path.setAttribute("d", guides.join(" "));
  map.append(path);
}
