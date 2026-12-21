import { atIndex, required } from "./guards.ts";
import type * as T from "./types.ts";
import type { Size, Link } from "./diagram.ts";
import { placeHeaders, visibleClusters, renderClusters } from "./subgraphs.ts";
import { leader, bendHandles } from "./transition-layout.ts";
import { positionGraph } from "./manual-layout.ts";
import { diagram, routePath } from "./diagram.ts";
export function value(v: T.Value): string {
  if (v.fields)
    return (
      String(v.v ?? "") +
      "{" +
      v.fields.map((f) => f.name + ": " + value(f.value)).join(", ") +
      "}"
    );
  if (v.items) return "[" + v.items.map(value).join(", ") + "]";
  if (v.entries)
    return v.entries.map(([k, x]) => value(k) + " → " + value(x)).join(", ");
  return String(v.v ?? v.k);
}

export function highlightTransitions(container: Element) {
  const map = container.querySelector<SVGSVGElement>(".map");
  if (!map) return;
  const edges = map.querySelectorAll<SVGElement>("path[data-from]");
  function highlight(id: string | null | undefined) {
    for (const edge of edges) {
      const linked = edge.dataset.from === id || edge.dataset.toState === id;
      edge.classList.toggle("mutedEdge", id != null && !linked);
      edge.classList.toggle("linkedEdge", id != null && linked);
    }
  }
  for (const node of map.querySelectorAll<SVGElement>(".node")) {
    node.onmouseenter = node.onfocus = () => {
      highlight(node.dataset.index);
    };
    node.onmouseleave = node.onblur = () => {
      highlight(null);
    };
  }
}
// Adjacent ranges can share rows without crossing any link. Alternate
// direction so row breaks join vertically and reverse edges have their own lane.
function foldedRows(nodes: Size[], edges: Link[]) {
  const cols = Math.min(3, nodes.length);
  const w = Math.max(...nodes.map((n) => n.width)),
    h = Math.max(...nodes.map((n) => n.height));
  const dx = w + 42,
    dy = h + 30;
  const placed = nodes.map((node, i) => {
    const row = Math.floor(i / cols),
      col = row % 2 ? cols - 1 - (i % cols) : i % cols;
    return { ...node, x: col * dx + dx / 2, y: row * dy + dy / 2 };
  });
  const routes = edges.map(({ from, to }) => {
    const a = atIndex(placed, from),
      b = atIndex(placed, to);
    const x = Math.sign(b.x - a.x),
      y = Math.sign(b.y - a.y);
    const gap = edges.some((e) => e.to === from && e.from === to) ? 6 : 0;
    return {
      width: 0,
      height: 0,
      x: (a.x + b.x) / 2,
      y: (a.y + b.y) / 2,
      points: [
        {
          x: a.x + (x * a.width) / 2 - y * gap,
          y: a.y + (y * a.height) / 2 + x * gap,
        },
        {
          x: b.x - (x * b.width) / 2 - y * gap,
          y: b.y - (y * b.height) / 2 + x * gap,
        },
      ],
    };
  });
  return {
    clusters: [],
    nodes: placed,
    edges: routes,
    width: cols * dx,
    height: Math.ceil(nodes.length / cols) * dy,
  };
}
type CachedLayout = { drawing: import("./geometry.ts").Base; labels: string[] };
const compactLayouts = new WeakMap<T.Graph, CachedLayout>(),
  labelledLayouts = new WeakMap<T.Graph, CachedLayout>();

export function draw(
  model: T.Model,
  selected: number,
  escape: T.Escape,
  showLabels?: boolean,
  session?: import("./geometry.ts").LayoutSession,
) {
  const graph = required(model.check.graph, "model.check.graph");
  const { states, edges, init } = graph;
  const dense = !(showLabels ?? edges.length <= 12);
  const layouts = dense ? compactLayouts : labelledLayouts;
  const names = edges.map((e) => {
    const name = model.units[e.unit]?.name;
    const count = e.count ?? 1;
    return count > 1
      ? name
        ? name + " ×" + count
        : count + " transitions"
      : (name ?? "Step");
  });
  const stateName = (i: number) => {
    const state = atIndex(states, i);
    return state.path?.length
      ? (state.id != null ? "S" + state.id + " · " : "") +
          state.path.join(" › ")
      : state.label != null
        ? (state.id != null ? "S" + state.id + " · " : "") + state.label
        : (state.count ?? 1) > 1
          ? "S" +
            required(state.start, "range start") +
            "–" +
            (required(state.end, "states[i].end") - 1)
          : "S" + (state.id ?? i);
  };
  if (!layouts.has(graph)) {
    const clusters = visibleClusters(graph);
    const values = states.map((s) =>
      !s.count && s.globals && Object.keys(s.globals).length === 1
        ? value(atIndex(Object.values(s.globals), 0))
        : "",
    );
    const short = (i: number) => {
      const state = atIndex(states, i);
      return clusters.length && state.path?.length
        ? state.id != null
          ? "S" + state.id + (state.title ? " · " + state.title : "")
          : (state.title ?? stateName(i))
        : state.path?.length && stateName(i).length > 23
          ? (state.id != null ? "S" + state.id + " · " : "… › ") +
            required(state.path.at(-1), "states[i].path.at(-1)").slice(0, 16)
          : stateName(i);
    };
    const labels = values.map((v, i) =>
      v && v.length <= 20 && values.indexOf(v) === values.lastIndexOf(v)
        ? v
        : short(i).length > 23
          ? short(i).slice(0, 22) + "…"
          : short(i),
    );
    const arrange =
      !clusters.length &&
      states[0]?.count &&
      dense &&
      edges.every((e) => Math.abs(e.from - e.to) === 1)
        ? foldedRows
        : diagram;
    const drawing = arrange(
      labels.map((s, i) => ({
        width: Math.max(
          atIndex(states, i).bundle || (atIndex(states, i).count ?? 1) > 1
            ? 130
            : clusters.length
              ? 100
              : 46,
          8.6 * s.length + 26,
        ),
        height:
          atIndex(states, i).bundle || (atIndex(states, i).count ?? 1) > 1
            ? 58
            : 40,
      })),
      edges.map((e, i) => ({
        ...e,
        label: dense ? "" : atIndex(names, i).slice(0, 26),
      })),
      false,
      clusters,
    );
    placeHeaders(drawing);
    layouts.set(graph, { drawing, labels });
  }
  const { drawing, labels } = required(
    layouts.get(graph),
    "layouts.get(graph)",
  );
  const g = session ? positionGraph(drawing, graph, session) : drawing;
  const paths: string[] = [],
    hits: string[] = [],
    leaders: string[] = [],
    tags: string[] = [];
  edges.forEach(({ from, to }, i) => {
    const { points, x, y, width } = atIndex(g.edges, i);
    const name = atIndex(names, i),
      color =
        model.styles?.edge(model.units[atIndex(edges, i).unit]?.name ?? "") ||
        "var(--edge)";
    const title = escape(
      stateName(from) + " → " + stateName(to) + " · " + name,
    );
    const drag = session ? 'data-route="' + i + '"' : "";
    const routeTip =
      " · Click to pin endpoint handles" +
      (session?.routing === "orthogonal"
        ? " · Drag segment to slide · Shift-drag to add a bend · Double-click to reset route"
        : " · Drag a segment to add a bend · Double-click to reset route");
    if (session) {
      hits.push(
        `<path class="edgeHit" ${drag} d="${routePath(points)}"><title>${title}${routeTip}</title></path>`,
      );
      if (!dense)
        leaders.push(
          `<path class="edgeLeader" d="${leader(atIndex(g.edges, i))}"/>`,
        );
    }
    paths.push(
      `<path ${drag} d="${routePath(points)}" data-from="${from}" data-to-state="${to}" stroke="${color}" marker-end="url(#arrow)"><title>${title}${session ? routeTip : ""}</title></path>`,
    );
    if (!dense)
      tags.push(
        `<g class="edgeTag" ${drag} transform="translate(${x} ${y})" style="color:${model.styles?.edge(model.units[atIndex(edges, i).unit]?.name ?? "") || "var(--text)"}"><title>${title}${session ? " · Drag label · Double-click to reset" : ""}</title><rect x="${-width / 2}" y="-13" width="${width}" height="26" rx="7"/><text>${escape(name.length > 26 ? name.slice(0, 25) + "…" : name)}</text></g>`,
      );
  });
  const nodes = g.nodes.map(({ x, y, width }, i) => {
    const s = atIndex(states, i),
      id = s.id ?? i;
    if ((s.count ?? 1) > 1 || s.bundle) {
      const tip =
        escape(stateName(i)) +
        " · " +
        (s.count ?? 1) +
        (s.count === 1 ? " state · " : " states · ") +
        (s.internal ?? 0) +
        " internal transitions" +
        (s.initial ? " · Includes initial state" : "");
      return `<g class="node bundle ${i === selected ? "selected" : ""}" tabindex="0" role="button" aria-expanded="false" aria-label="Expand ${tip}" data-group="${i}" data-index="${i}" transform="translate(${x} ${y})">
        <title>${tip}</title>
        <rect class="ring" x="${-width / 2 - 4}" y="-33" width="${width + 8}" height="66" rx="15"/>
        <rect x="${-width / 2}" y="-29" width="${width}" height="58" rx="11"/>
        <text y="-9">${escape(labels[i])}</text><text y="11" class="count">${(s.count ?? 1).toLocaleString()} ${s.count === 1 ? "state" : "states"}  +</text></g>`;
    }
    const name = labels[i],
      color = model.styles?.state(atIndex(states, i)) || "var(--accent)";
    return `<g class="node ${selected === i ? "selected" : ""}" style="color:${color}" tabindex="0" role="button" aria-label="Inspect state ${id}" data-index="${i}" data-state="${id}" transform="translate(${x} ${y})">
      <title>${escape(s.label != null ? stateName(i) : name)}${init.includes(i) ? " · Initial state" : ""}</title>
      <rect class="ring" x="${-width / 2 - 4}" y="-24" width="${width + 8}" height="48" rx="15"/><rect x="${-width / 2}" y="-20" width="${width}" height="40" rx="11"/><text>${escape(name)}</text></g>`;
  });
  return `<svg class="map" viewBox="${g.left ?? 0} ${g.top ?? 0} ${g.width} ${g.height}" style="--diagram-w:${g.width}px;--diagram-h:${g.height}px">
    <defs><marker id="arrow" viewBox="0 0 10 10" refX="8" refY="5" markerWidth="6" markerHeight="6" orient="auto"><path d="M0 0 10 5 0 10Z" fill="context-stroke"/></marker></defs>
    ${renderClusters(g.clusters, escape)}
    <g stroke-width="1.7" fill="none">${hits.join("")}${paths.join("")}${leaders.join("")}</g>${tags.join("")}${nodes.join("")}<g class="bendHandles">${session ? bendHandles(g.edges) : ""}</g></svg>`;
}
