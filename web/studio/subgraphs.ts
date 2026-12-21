import { atIndex } from "./guards.ts";
import type * as T from "./types.ts";
import type * as G from "./geometry.ts";
export function visibleClusters(graph: T.Graph) {
  if (!graph.tree) return [];
  const boxes = [];
  for (const row of graph.tree.rows) {
    if (!row.open) continue;
    const members: number[] = [];
    let count = 0;
    graph.states.forEach((s, i) => {
      if (
        s.page == null &&
        s.start != null &&
        s.end != null &&
        row.start <= s.start &&
        s.end <= row.end
      ) {
        members.push(i);
        count += s.count ?? 1;
      }
    });
    if (members.length) boxes.push({ ...row, members, count });
  }
  return boxes;
}
// Reserve a clickable strip in the first clear gap between crossing links.
// Clip each segment to the header band before projecting it onto the x axis.
export function placeHeaders({
  clusters,
  edges,
}: Pick<G.Base, "clusters" | "edges">) {
  for (const box of clusters) {
    const left = box.x - box.width / 2,
      top = box.y - box.height / 2;
    const blocked: [number, number][] = [];
    for (const { points, x, y, width, height } of edges) {
      if (width && y + height / 2 >= top && y - height / 2 <= top + 38)
        blocked.push([x - width / 2 - 5, x + width / 2 + 5]);
      for (let i = 1; i < points.length; i++) {
        let a = atIndex(points, i - 1),
          b = atIndex(points, i);
        if (a.y > b.y) [a, b] = [b, a];
        if (b.y < top || a.y > top + 38) continue;
        const slope = (b.x - a.x) / (b.y - a.y || 1);
        const start = a.x + Math.max(0, top - a.y) * slope;
        const end = b.x - Math.max(0, b.y - top - 38) * slope;
        blocked.push([Math.min(start, end) - 6, Math.max(start, end) + 6]);
      }
    }
    const wanted = 55 + String(box.count).length * 8 + box.title.length * 9;
    const right = left + box.width - 5;
    let cursor = left + 5,
      best = 0,
      offset = 5;
    blocked.push([right, right]);
    for (const [start, end] of blocked.sort(
      (a, b) => atIndex(a, 0) - atIndex(b, 0),
    )) {
      if (start - cursor > best) {
        offset = cursor - left;
        best = start - cursor;
        if (best >= wanted) break;
      }
      cursor = Math.max(cursor, end);
      if (cursor >= right) break;
    }
    box.headerX = best < 90 ? 5 : offset;
    box.headerWidth = Math.min(wanted, best < 90 ? box.width - 10 : best);
  }
}
export function renderClusters(boxes: G.Cluster[] = [], esc: T.Escape) {
  return boxes
    .map(
      ({
        key,
        title,
        path,
        depth,
        count,
        x,
        y,
        width,
        height,
        headerX,
        headerWidth = width - 10,
      }) => {
        const name = esc(path.join(" › "));
        const number = count.toLocaleString();
        const limit = Math.max(
          3,
          Math.floor((headerWidth - 45 - number.length * 8) / 9),
        );
        const label = esc(
          title.length > limit ? title.slice(0, limit - 1) + "…" : title,
        );
        return `<g class="cluster" data-cluster="${key}" transform="translate(${x - width / 2} ${y - height / 2})" style="--surface:var(--layer-${1 + (depth % 3)})">
      <rect width="${width}" height="${height}" rx="14"/>
      <g class="clusterHeader" transform="translate(${headerX ?? 5} 0)" data-collapse="${key}" role="button" tabindex="0" aria-expanded="true" aria-label="Collapse ${name}">
        <title>Collapse ${name} · ${number} visible state${count === 1 ? "" : "s"}</title>
        <rect y="4" width="${headerWidth}" height="30" rx="8"/>
        <path d="M8 17 l5 5 5 -5" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" fill="none"/>
        <text x="26" y="19">${label}</text>
        <text class="clusterSize" x="${headerWidth - 8}" y="19">${number}</text>
      </g></g>`;
      },
    )
    .join("");
}
