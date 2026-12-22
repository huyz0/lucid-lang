import type { Process } from "./types.js";
import { arrowUrl, Label, r } from "./svg.js";
import { measure, type Font } from "./text.js";
import { theme } from "./theme.js";

const NODE_FONT: Font = { kind: "mono", size: 12 };
const NODE_H = 22;
const GAP = 16;
const LANE = 10;
const DONE_W = 44;

export interface StepNode {
  at: number;
  label: string;
  line: number;
  progress: boolean;
  x: number;
  y: number;
  w: number;
  h: number;
}

export interface StepEdge {
  from: number;
  /** Target position, or -1 for the finish node. */
  to: number;
  d: string;
}

export interface ProcessLayout {
  width: number;
  height: number;
  nodes: StepNode[];
  edges: StepEdge[];
  /** The finish node, when some step can end the process. */
  done: { x: number; y: number; w: number; h: number } | null;
}

/**
 * Lays out a process as a column of steps in program order. An edge to the
 * next step is a short arrow down; any other edge (a loop back or a jump
 * ahead) goes around the right side, each in its own lane. Edges to the finish
 * node that skip steps go around the left side.
 */
export function layoutProcess(p: Process): ProcessLayout {
  const steps = [...p.steps].sort((a, b) => a.at - b.at);
  const w = Math.max(60, ...steps.map((s) => measure(s.label, NODE_FONT) + 20));
  const index = new Map(steps.map((s, i) => [s.at, i]));
  const anyDone = steps.some((s) => s.done);
  const leftEdges = steps.filter((s, i) => s.done && i !== steps.length - 1).length;
  const left = leftEdges * LANE + (leftEdges > 0 ? 6 : 0);
  const top = (i: number) => i * (NODE_H + GAP);
  const nodes: StepNode[] = steps.map((s, i) => ({
    at: s.at,
    label: s.label,
    line: s.line,
    progress: s.progress,
    x: left,
    y: top(i),
    w,
    h: NODE_H,
  }));
  const edges: StepEdge[] = [];
  let right = 0;
  let leftLane = 0;
  const cx = left + w / 2;
  steps.forEach((s, i) => {
    for (const to of s.next) {
      const j = index.get(to);
      if (j === undefined) {
        continue;
      }
      if (j === i + 1) {
        edges.push({ from: s.at, to, d: `M ${r(cx)} ${top(i) + NODE_H} V ${top(j) - 1}` });
      } else {
        right += 1;
        const lane = left + w + 6 + right * LANE;
        const y1 = top(i) + NODE_H / 2 + 4;
        const y2 = top(j) + NODE_H / 2 - 4;
        edges.push({
          from: s.at,
          to,
          d: `M ${r(left + w)} ${y1} H ${r(lane)} V ${y2} H ${r(left + w + 1)}`,
        });
      }
    }
    if (s.done) {
      const doneTop = top(steps.length);
      if (i === steps.length - 1) {
        edges.push({ from: s.at, to: -1, d: `M ${r(cx)} ${top(i) + NODE_H} V ${doneTop - 1}` });
      } else {
        leftLane += 1;
        const lane = left - 6 - (leftLane - 1) * LANE;
        edges.push({
          from: s.at,
          to: -1,
          d: `M ${r(left)} ${top(i) + NODE_H / 2} H ${r(lane)} V ${doneTop + NODE_H / 2} H ${r(cx - DONE_W / 2 - 1)}`,
        });
      }
    }
  });
  const done = anyDone
    ? { x: cx - DONE_W / 2, y: top(steps.length), w: DONE_W, h: NODE_H }
    : null;
  const height = done ? done.y + done.h : top(steps.length) - GAP;
  return { width: left + w + 6 + right * LANE + (right > 0 ? 4 : 0), height: Math.max(height, 0), nodes, edges, done };
}

export interface ProcessGraphProps {
  layout: ProcessLayout;
  idPrefix: string;
  /** Copies at each step label (and `done`), shown as badges. */
  here?: Map<string, string[]>;
  x?: number;
  y?: number;
}

/** Draws a laid-out process at (x, y). */
export function ProcessGraph({ layout, idPrefix, here, x = 0, y = 0 }: ProcessGraphProps) {
  const badgeFont: Font = { kind: "sans", size: 10, bold: true };
  const badges = (label: string, bx: number, by: number) => {
    const who = here?.get(label) ?? [];
    let at = bx + 4;
    return who.map((name) => {
      const bw = Math.max(16, measure(name, badgeFont) + 8);
      const el = (
        <g key={name}>
          <rect x={r(at)} y={by + 3} width={r(bw)} height={16} rx={8} fill={theme.accent} />
          <Label x={r(at + bw / 2)} y={by + 15} font={badgeFont} fill="#fff" anchor="middle">
            {name}
          </Label>
        </g>
      );
      at += bw + 3;
      return el;
    });
  };
  return (
    <g transform={`translate(${r(x)} ${r(y)})`}>
      {layout.edges.map((e, i) => (
        <path
          key={i}
          d={e.d}
          fill="none"
          stroke={theme.muted}
          strokeWidth={1.2}
          markerEnd={arrowUrl(idPrefix)}
        />
      ))}
      {layout.nodes.map((n) => {
        const active = (here?.get(n.label) ?? []).length > 0;
        return (
          <g key={n.at}>
            <title>{`${n.label} (line ${n.line})`}</title>
            <rect
              x={r(n.x)}
              y={n.y}
              width={r(n.w)}
              height={n.h}
              rx={5}
              fill={active ? theme.accentSoft : theme.panel}
              stroke={active ? theme.accent : theme.line}
              strokeWidth={n.progress ? 2 : 1}
            />
            <Label x={r(n.x + n.w / 2)} y={n.y + 15} font={NODE_FONT} anchor="middle">
              {n.label}
            </Label>
            {badges(n.label, layout.width, n.y)}
          </g>
        );
      })}
      {layout.done && (
        <g>
          <rect
            x={r(layout.done.x)}
            y={layout.done.y}
            width={layout.done.w}
            height={layout.done.h}
            rx={11}
            fill={theme.background}
            stroke={theme.muted}
            strokeDasharray="3 2"
          />
          <Label
            x={r(layout.done.x + layout.done.w / 2)}
            y={layout.done.y + 15}
            font={{ kind: "sans", size: 11 }}
            fill={theme.muted}
            anchor="middle"
          >
            done
          </Label>
          {badges("done", layout.width, layout.done.y)}
        </g>
      )}
    </g>
  );
}
