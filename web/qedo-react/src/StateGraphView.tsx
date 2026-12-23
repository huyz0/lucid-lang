import type { ReactNode } from "react";
import dagre from "@dagrejs/dagre";
import type { Model, State, StateGraph, Trace } from "./types.js";
import { rows, stepName } from "./rows.js";
import { arrowUrl, Frame, Label, r, useIdPrefix } from "./svg.js";
import { measure, truncate, type Font } from "./text.js";
import { colourOf, textOn, theme } from "./theme.js";

const PAD = 20;
const TITLE: Font = { kind: "sans", size: 16, bold: true };
const NODE: Font = { kind: "mono", size: 11 };
const EDGE: Font = { kind: "sans", size: 9 };
const NODE_H = 24;
const MAX_LABEL = 230;

/** A short text for a state: its values when few, else its number. */
export function stateLabel(model: Model, s: State, index: number): string {
  const rs = rows(model, s).filter((x) => x.group !== "shown");
  const text = rs.map((x) => x.text).join(", ");
  return rs.length <= 4 && text.length <= 40 ? text : `s${index}`;
}

/** Graph state numbers along a trace (-1 where a state is not in the graph). */
export function tracePath(graph: StateGraph, trace: Trace | null): number[] {
  if (trace === null) return [];
  const index = new Map(graph.states.map((s, i) => [JSON.stringify(s), i]));
  return trace.steps.map((s) => index.get(JSON.stringify(s.state)) ?? -1);
}

/** The step an edge takes: the action, or for a process the copy and step. */
export function edgeLabel(model: Model, graph: StateGraph, e: StateGraph["edges"][number]): string {
  const u = model.units[e.unit];
  if (u.kind === "process" && u.owner !== null) {
    const at = graph.states[e.from].actors.find((a) => a.copy === u.owner)?.at;
    return `${u.owner} ${at ?? "step"}`;
  }
  return stepName(model, e.unit);
}

export interface StateGraphViewProps {
  model: Model;
  graph: StateGraph;
  /** Highlight the path this trace takes through the graph. */
  trace?: Trace | null;
  /** Highlight one state. */
  selected?: number | null;
  title?: string;
  className?: string;
}

/**
 * The whole reachable state graph of a small model, in layers by distance from
 * the initial states. Edges are labelled with the step taken; a trace's path
 * is highlighted.
 */
export function StateGraphView({ model, graph, trace = null, selected = null, title = "State graph", className }: StateGraphViewProps) {
  const idPrefix = useIdPrefix();
  const n = graph.states.length;
  const showEdgeLabels = graph.edges.length <= 40;
  const labels = graph.states.map((s, i) => truncate(stateLabel(model, s, i), NODE, MAX_LABEL));

  // Layered layout (Sugiyama style) by dagre.
  const g = new dagre.graphlib.Graph({ multigraph: true });
  g.setGraph({ rankdir: "TB", nodesep: 24, ranksep: 46, edgesep: 12, marginx: 0, marginy: 0 });
  labels.forEach((l, i) => g.setNode(String(i), { width: measure(l, NODE) + 16, height: NODE_H }));
  graph.edges.forEach((e, i) => {
    const text = showEdgeLabels ? edgeLabel(model, graph, e) : "";
    g.setEdge(
      String(e.from),
      String(e.to),
      { width: text ? measure(text, EDGE) + 4 : 0, height: text ? 12 : 0, labelpos: "c" },
      String(i),
    );
  });
  dagre.layout(g);

  const top = PAD + 48;
  const left = PAD;
  const info = g.graph();
  const width = Math.max(320, (info.width ?? 0) + PAD * 2, PAD * 2 + measure(title, TITLE));
  const height = top + (info.height ?? 0) + PAD;
  const dx = left + (width - PAD * 2 - (info.width ?? 0)) / 2;

  const path = tracePath(graph, trace);
  const onPath = new Set<string>();
  for (let i = 1; i < path.length; i++) onPath.add(`${path[i - 1]}>${path[i]}`);
  const pathStates = new Set(path);

  const edges: ReactNode[] = graph.edges.map((e, i) => {
    const le = g.edge({ v: String(e.from), w: String(e.to), name: String(i) });
    const pts = (le.points ?? []).map((p: { x: number; y: number }) => ({ x: p.x + dx, y: p.y + top }));
    const hot = onPath.has(`${e.from}>${e.to}`);
    let d = `M ${r(pts[0].x)} ${r(pts[0].y)}`;
    for (let k = 1; k < pts.length - 1; k++) {
      const mx = (pts[k].x + pts[k + 1].x) / 2;
      const my = (pts[k].y + pts[k + 1].y) / 2;
      d += ` Q ${r(pts[k].x)} ${r(pts[k].y)} ${r(mx)} ${r(my)}`;
    }
    const end = pts[pts.length - 1];
    d += ` L ${r(end.x)} ${r(end.y)}`;
    return (
      <g key={i}>
        <path
          d={d}
          fill="none"
          stroke={hot ? theme.accent : theme.faint}
          strokeWidth={hot ? 2 : 1}
          markerEnd={arrowUrl(idPrefix, hot ? "accent" : "plain")}
        />
        {showEdgeLabels && le.x !== undefined && le.y !== undefined && (
          <Label x={r(le.x + dx)} y={r(le.y + top + 3)} font={EDGE} fill={hot ? theme.accent : theme.muted} anchor="middle" halo>
            {edgeLabel(model, graph, e)}
          </Label>
        )}
      </g>
    );
  });
  const nodes: ReactNode[] = graph.states.map((s, i) => {
    const node = g.node(String(i));
    const p = { x: node.x - node.width / 2 + dx, y: node.y - NODE_H / 2 + top, w: node.width };
    const init = graph.init.includes(i);
    const hot = pathStates.has(i);
    const sel = selected === i;
    const colour = s.colour === undefined ? null : colourOf(s.colour);
    const fill = sel ? theme.accent : (colour ?? (hot ? theme.accentSoft : theme.panel));
    return (
      <g key={i}>
        <title>{`s${i}: ${rows(model, s).map((x) => `${x.label} = ${x.text}`).join(", ")}`}</title>
        <rect
          x={r(p.x)}
          y={r(p.y)}
          width={r(p.w)}
          height={NODE_H}
          rx={12}
          fill={fill}
          stroke={hot || sel ? theme.accent : theme.line}
          strokeWidth={init ? 2.5 : 1}
        />
        <Label x={r(p.x + p.w / 2)} y={r(p.y + 16)} font={NODE} fill={sel ? "#fff" : textOn(fill)} anchor="middle">
          {labels[i]}
        </Label>
      </g>
    );
  });
  return (
    <Frame width={width} height={height} title={title} idPrefix={idPrefix} className={className}>
      <Label x={PAD} y={PAD + 18} font={TITLE}>
        {title}
      </Label>
      <Label x={PAD} y={PAD + 36} font={{ kind: "sans", size: 11 }} fill={theme.muted}>
        {`${n} states, ${graph.edges.length} steps; thick border: initial state`}
      </Label>
      {edges}
      {nodes}
    </Frame>
  );
}
