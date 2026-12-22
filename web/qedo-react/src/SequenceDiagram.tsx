import type { ReactNode } from "react";
import type { Model, State, Trace, Value } from "./types.js";
import { stepName } from "./rows.js";
import { arrowUrl, Frame, Label, r, useIdPrefix } from "./svg.js";
import { measure, truncate, type Font } from "./text.js";
import { theme } from "./theme.js";
import { show } from "./values.js";

const PAD = 20;
const TITLE: Font = { kind: "sans", size: 16, bold: true };
const LANE_HEAD: Font = { kind: "sans", size: 12, bold: true };
const STEP: Font = { kind: "mono", size: 11 };
const MSG: Font = { kind: "mono", size: 11 };
const NUM: Font = { kind: "sans", size: 11 };
const ROW_H = 40;
const MIN_LANE = 130;
/** Short names for the steps the environment takes. */
const SHORT: Record<string, string> = { lose: "lose", duplicate: "duplicate", tick: "tick", crash: "crash", restart: "restart" };

/** The lane for steps no actor takes: top-level actions, losses, ticks. */
export const ENVIRONMENT = "environment";

/** A message arrow: sent at one step, then received, lost, or still in flight. */
export interface Message {
  msg: Value;
  from: string;
  sent: number;
  to: string | null;
  /** Step where it was received or lost; null while in flight at the end. */
  ended: number | null;
  fate: "received" | "lost" | "in flight";
}

function key(v: Value): string {
  return JSON.stringify(v);
}

/** Messages in every queue of a state, as a multiset of keys. */
function queued(s: State): Map<string, number> {
  const out = new Map<string, number>();
  for (const q of s.channels) {
    for (const m of q.messages) {
      out.set(key(m), (out.get(key(m)) ?? 0) + 1);
    }
  }
  return out;
}

/**
 * Pairs sends with receives. A receive takes the oldest unmatched send of an
 * equal message; a step that removes a message without receiving it (a lossy
 * channel) loses the oldest such send; a duplicated message gets its own
 * arrow from the environment.
 */
export function messages(model: Model, trace: Trace): Message[] {
  const out: Message[] = [];
  const open = () => out.filter((m) => m.ended === null);
  trace.steps.forEach((step, i) => {
    if (i === 0) return;
    const owner = step.unit === null ? null : model.units[step.unit].owner;
    const lane = owner ?? ENVIRONMENT;
    for (const ev of step.events) {
      if (ev.kind === "receive") {
        const m = open().find((o) => key(o.msg) === key(ev.msg));
        if (m) {
          m.to = ev.who ?? lane;
          m.ended = i;
          m.fate = "received";
        }
      }
    }
    for (const ev of step.events) {
      if (ev.kind === "send") {
        out.push({ msg: ev.msg, from: ev.who ?? lane, sent: i, to: null, ended: null, fate: "in flight" });
      }
    }
    const kind = step.unit === null ? null : model.units[step.unit].kind;
    if (kind === "lose" || kind === "duplicate" || kind === "crash" || kind === "restart") {
      const before = queued(trace.steps[i - 1].state);
      const after = queued(step.state);
      for (const [k, n] of before) {
        for (let gone = n - (after.get(k) ?? 0); gone > 0; gone--) {
          const m = open().find((o) => key(o.msg) === k && o.sent < i);
          if (m) {
            m.ended = i;
            m.fate = "lost";
          }
        }
      }
      for (const [k, n] of after) {
        for (let extra = n - (before.get(k) ?? 0); extra > 0; extra--) {
          out.push({ msg: JSON.parse(k) as Value, from: ENVIRONMENT, sent: i, to: null, ended: null, fate: "in flight" });
        }
      }
    }
  });
  return out;
}

export interface SequenceDiagramProps {
  model: Model;
  trace: Trace;
  title?: string;
  selected?: number | null;
  onSelect?: (step: number) => void;
  className?: string;
}

/**
 * A trace as a sequence diagram: one lane per actor copy, time going down,
 * one row per step with the step's name on the lane of the copy that took it,
 * and an arrow per message from where it was sent to where it was received.
 * Lost messages end in a cross; messages still queued at the end trail off. A
 * copy part-way through its process has its lane shaded between steps.
 */
export function SequenceDiagram({ model, trace, title = "Sequence", selected = null, onSelect, className }: SequenceDiagramProps) {
  const idPrefix = useIdPrefix();
  const steps = trace.steps;
  const msgs = messages(model, trace);

  // Lanes: every actor copy, then the environment if anything happens there.
  const lanes = (steps[0]?.state.actors ?? []).map((a) => a.copy);
  const owners = steps.map((s) => (s.unit === null ? null : (model.units[s.unit].owner ?? ENVIRONMENT)));
  if (owners.includes(ENVIRONMENT) || msgs.some((m) => m.from === ENVIRONMENT || m.to === ENVIRONMENT)) {
    lanes.push(ENVIRONMENT);
  }
  const labelOf = (i: number) => {
    const s = steps[i];
    const u = s.unit === null ? null : model.units[s.unit];
    const named = s.events.find((e) => e.kind === "step");
    if (u?.kind === "process" && named?.kind === "step") return named.name;
    if (u !== null && u.kind in SHORT) return SHORT[u.kind];
    return stepName(model, s.unit);
  };
  const boxW = (i: number) => measure(truncate(labelOf(i), STEP, laneW - 24), STEP) + 14;
  const laneW = Math.max(
    MIN_LANE,
    ...lanes.map((l) => measure(l, LANE_HEAD) + 24),
    ...steps.map((_, i) => (i === 0 ? 0 : Math.min(220, measure(labelOf(i), STEP) + 20))),
  );
  const numW = 34;
  const laneX = new Map(lanes.map((l, i) => [l, PAD + numW + i * laneW + laneW / 2]));
  const headTop = PAD + 34;
  const rowTop = headTop + 40;
  const rowY = (i: number) => rowTop + (i - 1) * ROW_H + ROW_H / 2;
  const last = Math.max(1, steps.length - 1);
  const bodyBottom = rowTop + last * ROW_H + 10;
  const width = Math.max(PAD * 2 + numW + lanes.length * laneW, Math.min(PAD * 2 + measure(title, TITLE), 900));
  let height = bodyBottom + PAD;
  const failure = trace.failure ? truncate(trace.failure, { kind: "sans", size: 12 }, width - PAD * 2) : null;
  if (failure) height += 22;

  const parts: ReactNode[] = [];
  // Shading where a copy is between the steps of its process.
  for (const lane of lanes) {
    const cx = laneX.get(lane)!;
    for (let i = 1; i < steps.length; i++) {
      const a = steps[i].state.actors.find((s) => s.copy === lane);
      const mid = a !== undefined && a.at !== null && a.at !== "start" && !a.done;
      if (mid) {
        parts.push(
          <rect key={`sh-${lane}-${i}`} x={r(cx - 7)} y={r(rowY(i))} width={14} height={ROW_H} fill={theme.shade} />,
        );
      }
    }
  }
  // Lane heads and lines.
  for (const lane of lanes) {
    const cx = laneX.get(lane)!;
    const env = lane === ENVIRONMENT;
    const w = laneW - 16;
    parts.push(
      <g key={`lane-${lane}`}>
        <rect
          x={r(cx - w / 2)}
          y={headTop}
          width={r(w)}
          height={26}
          rx={6}
          fill={env ? theme.background : theme.panel}
          stroke={theme.line}
          strokeDasharray={env ? "4 3" : undefined}
        />
        <Label x={r(cx)} y={headTop + 17} font={LANE_HEAD} fill={env ? theme.muted : theme.ink} anchor="middle">
          {truncate(lane, LANE_HEAD, w - 8)}
        </Label>
        <path d={`M ${r(cx)} ${headTop + 26} V ${bodyBottom}`} stroke={theme.line} strokeDasharray="3 3" />
      </g>,
    );
  }
  const rowParts: ReactNode[] = [];
  const lines: ReactNode[] = [];
  const labels: ReactNode[] = [];
  // Rows.
  for (let i = 1; i < steps.length; i++) {
    const y = rowY(i);
    const isSel = selected === i;
    const lane = owners[i];
    const stutter = steps[i].unit === null;
    const row: ReactNode[] = [];
    if (isSel) {
      row.push(<rect key="sel" x={PAD} y={r(y - ROW_H / 2)} width={r(width - PAD * 2)} height={ROW_H} fill={theme.accentSoft} opacity={0.6} />);
    }
    row.push(
      <Label key="n" x={PAD + numW - 8} y={r(y + 4)} font={NUM} fill={isSel ? theme.accent : theme.muted} anchor="end">
        {String(i)}
      </Label>,
    );
    if (stutter) {
      row.push(
        <Label key="s" x={r(PAD + numW + 6)} y={r(y + 4)} font={STEP} fill={theme.faint}>
          nothing more happens
        </Label>,
      );
    } else if (lane !== null) {
      const cx = laneX.get(lane)!;
      const label = truncate(labelOf(i), STEP, laneW - 24);
      const bw = boxW(i);
      row.push(
        <rect
          key="b"
          x={r(cx - bw / 2)}
          y={r(y - 10)}
          width={r(bw)}
          height={20}
          rx={4}
          fill={lane === ENVIRONMENT ? theme.unknownSoft : theme.card}
          stroke={lane === ENVIRONMENT ? theme.unknown : theme.ink}
        />,
        <Label key="t" x={r(cx)} y={r(y + 4)} font={STEP} anchor="middle">
          {label}
        </Label>,
      );
    }
    rowParts.push(
      <g key={`row${i}`} onClick={onSelect ? () => onSelect(i) : undefined} style={onSelect ? { cursor: "pointer" } : undefined}>
        <title>{`${i}. ${steps[i].text}`}</title>
        <rect x={PAD} y={r(y - ROW_H / 2)} width={r(width - PAD * 2)} height={ROW_H} fill="transparent" />
        {row}
      </g>,
    );
  }
  // Messages: lines under the step boxes, names over them.
  msgs.forEach((m, mi) => {
    const x1 = laneX.get(m.from);
    if (x1 === undefined) return;
    const y1 = rowY(m.sent) + 10;
    const text = truncate(show(m.msg), MSG, laneW * 1.6);
    if (m.fate === "received" && m.to !== null && laneX.has(m.to)) {
      const x2 = laneX.get(m.to)!;
      const y2 = rowY(m.ended!) - 10;
      const dir = x2 >= x1 ? 1 : -1;
      const self = x1 === x2;
      const d = self
        ? `M ${r(x1)} ${r(y1)} C ${r(x1 + 50)} ${r(y1)} ${r(x1 + 50)} ${r(y2)} ${r(x1 + 2)} ${r(y2)}`
        : `M ${r(x1 + dir * 7)} ${r(y1)} L ${r(x2 - dir * 7)} ${r(y2)}`;
      const tx = self ? x1 + 54 : x1 + (x2 - x1) * 0.35;
      const ty = self ? (y1 + y2) / 2 + 4 : y1 + (y2 - y1) * 0.35 + 4;
      lines.push(
        <g key={`m${mi}`}>
          <title>{`${show(m.msg)}: sent at step ${m.sent}, received at step ${m.ended}`}</title>
          <path d={d} fill="none" stroke={theme.accent} strokeWidth={1.4} markerEnd={arrowUrl(idPrefix, "accent")} />
        </g>,
      );
      labels.push(
        <Label key={`ml${mi}`} x={r(tx)} y={r(ty)} font={MSG} fill={theme.accent} anchor={self ? "start" : "middle"} halo>
          {text}
        </Label>,
      );
    } else if (m.fate === "lost") {
      const y2 = rowY(m.ended!);
      const env = laneX.get(ENVIRONMENT);
      const lostBy = owners[m.ended!] === ENVIRONMENT && env !== undefined;
      // Lost by the environment: towards its step. Else away from the step, and
      // to the left from the last lane so the cross stays in the picture.
      const away = m.from === lanes[lanes.length - 1] ? -1 : 1;
      const x2 = lostBy ? env - (env >= x1 ? 1 : -1) * (boxW(m.ended!) / 2 + 8) : x1 + away * laneW * 0.6;
      const dir = x2 >= x1 ? 1 : -1;
      lines.push(
        <g key={`m${mi}`}>
          <title>{`${show(m.msg)}: sent at step ${m.sent}, lost at step ${m.ended}`}</title>
          <path d={`M ${r(x1 + dir * 7)} ${r(y1)} L ${r(x2)} ${r(y2)}`} fill="none" stroke={theme.fail} strokeWidth={1.4} strokeDasharray="5 3" />
          <path
            d={`M ${r(x2 - 5)} ${r(y2 - 5)} L ${r(x2 + 5)} ${r(y2 + 5)} M ${r(x2 - 5)} ${r(y2 + 5)} L ${r(x2 + 5)} ${r(y2 - 5)}`}
            stroke={theme.fail}
            strokeWidth={2}
          />
        </g>,
      );
      labels.push(
        <Label key={`ml${mi}`} x={r(x1 + (x2 - x1) * 0.35)} y={r(y1 + (y2 - y1) * 0.35 + 4)} font={MSG} fill={theme.fail} anchor="middle" halo>
          {text}
        </Label>,
      );
    } else {
      const y2 = bodyBottom - 4;
      const x2 = x1 + laneW * 0.45;
      lines.push(
        <g key={`m${mi}`}>
          <title>{`${show(m.msg)}: sent at step ${m.sent}, still queued at the end`}</title>
          <path d={`M ${r(x1 + 7)} ${r(y1)} L ${r(x2)} ${r(y2)}`} fill="none" stroke={theme.muted} strokeWidth={1.2} strokeDasharray="2 3" markerEnd={arrowUrl(idPrefix)} />
        </g>,
      );
      labels.push(
        <Label key={`ml${mi}`} x={r(x1 + 10)} y={r(y1 + 14)} font={MSG} fill={theme.muted} halo>
          {text}
        </Label>,
      );
    }
  });
  // A run that repeats forever: a bracket on the left from the cycle start.
  if (trace.loop_start !== null && steps.length > 1) {
    const y1 = rowY(Math.max(1, trace.loop_start)) - ROW_H / 2 + 4;
    const y2 = rowY(steps.length - 1) + ROW_H / 2 - 4;
    parts.push(
      <g key="loop">
        <title>{`steps ${trace.loop_start} to ${steps.length - 1} repeat forever`}</title>
        <path d={`M ${PAD + 8} ${r(y1)} H ${PAD + 2} V ${r(y2)} H ${PAD + 8}`} fill="none" stroke={theme.fail} strokeWidth={2} />
      </g>,
    );
  }
  if (failure) {
    parts.push(
      <Label key="fail" x={PAD} y={bodyBottom + 20} font={{ kind: "sans", size: 12 }} fill={theme.fail}>
        {failure}
      </Label>,
    );
  }
  return (
    <Frame width={width} height={height} title={title} idPrefix={idPrefix} className={className}>
      <Label x={PAD} y={PAD + 18} font={TITLE}>
        {truncate(title, TITLE, width - PAD * 2)}
      </Label>
      {parts}
      {lines}
      {rowParts}
      {labels}
    </Frame>
  );
}
