import type { ReactNode } from "react";
import type { Model, Trace } from "./types.js";
import { changed, rows, type Row } from "./rows.js";
import { arrowUrl, Frame, Label, r, useIdPrefix } from "./svg.js";
import { measure, truncate, wrap, type Font } from "./text.js";
import { theme } from "./theme.js";

const PAD = 20;
const TITLE: Font = { kind: "sans", size: 16, bold: true };
const HEAD: Font = { kind: "sans", size: 11 };
const NUM: Font = { kind: "sans", size: 12, bold: true };
const CELL: Font = { kind: "mono", size: 12 };
const ROW_H = 22;
const HEAD_LINES = 3;
const MIN_COL = 96;
const MAX_COL = 190;

export interface TraceTimelineProps {
  model: Model;
  trace: Trace;
  title?: string;
  /** The highlighted step. */
  selected?: number | null;
  onSelect?: (step: number) => void;
  className?: string;
}

/**
 * A trace as a table: one column per step (the action on top), one row per
 * variable, actor position and channel. Values a step changed are
 * highlighted; the others are greyed. A run that repeats forever shows an arrow
 * from the last step back to where the cycle starts.
 */
export function TraceTimeline({ model, trace, title = "Trace", selected = null, onSelect, className }: TraceTimelineProps) {
  const idPrefix = useIdPrefix();
  const steps = trace.steps;
  // Rows in first-seen order across the whole trace.
  const order: Row[] = [];
  const seen = new Set<string>();
  const cells = steps.map((s) => {
    const map = new Map<string, Row>();
    for (const row of rows(model, s.state)) {
      map.set(row.key, row);
      if (!seen.has(row.key)) {
        seen.add(row.key);
        order.push(row);
      }
    }
    return map;
  });
  const diffs = steps.map((s, i) => (i === 0 ? null : changed(model, steps[i - 1].state, s.state)));

  const labelW = Math.min(240, Math.max(60, ...order.map((o) => measure(o.label, CELL)))) + 16;
  const colW = steps.map((_, i) => {
    let w = MIN_COL;
    for (const row of order) {
      w = Math.max(w, measure(cells[i].get(row.key)?.text ?? "", CELL) + 16);
    }
    return Math.min(MAX_COL, w);
  });
  const colX: number[] = [];
  let x = PAD + labelW;
  for (const w of colW) {
    colX.push(x);
    x += w;
  }
  const tableRight = x;
  const loop = trace.loop_start;
  const top = PAD + 34 + (loop !== null ? 26 : 0);
  const headH = 22 + HEAD_LINES * 14;
  const bodyTop = top + headH;
  const bodyBottom = bodyTop + order.length * ROW_H;
  let height = bodyBottom + PAD;
  const failure = trace.failure ? truncate(trace.failure, { kind: "sans", size: 12 }, Math.max(400, tableRight - PAD)) : null;
  if (failure) {
    height += 22;
  }
  const width = Math.max(
    tableRight + PAD,
    PAD * 2 + (failure ? measure(failure, { kind: "sans", size: 12 }) : 0),
    Math.min(PAD * 2 + measure(title, TITLE), 900),
  );

  const parts: ReactNode[] = [];
  // Row stripes and labels.
  order.forEach((row, ri) => {
    const ry = bodyTop + ri * ROW_H;
    if (ri % 2 === 1) {
      parts.push(<rect key={`z${ri}`} x={PAD} y={ry} width={r(tableRight - PAD)} height={ROW_H} fill={theme.panel} />);
    }
    parts.push(
      <Label key={`l${ri}`} x={PAD + 6} y={ry + 15} font={CELL} fill={theme.muted}>
        {truncate(row.label, CELL, labelW - 12)}
      </Label>,
    );
  });
  // Columns.
  steps.forEach((step, i) => {
    const cx = colX[i];
    const w = colW[i];
    const isSel = selected === i;
    const head = i === 0 ? ["initial state"] : wrap(step.text, HEAD, w - 12).slice(0, HEAD_LINES);
    const col: ReactNode[] = [];
    if (isSel) {
      col.push(
        <rect key="sel" x={r(cx)} y={top} width={r(w)} height={r(bodyBottom - top)} fill={theme.accentSoft} opacity={0.6} />,
      );
    }
    col.push(
      <Label key="n" x={r(cx + 6)} y={top + 16} font={NUM} fill={isSel ? theme.accent : theme.ink}>
        {String(i)}
      </Label>,
    );
    head.forEach((line, li) => {
      col.push(
        <Label key={`h${li}`} x={r(cx + 6)} y={top + 32 + li * 14} font={HEAD} fill={theme.muted}>
          {line}
        </Label>,
      );
    });
    order.forEach((row, ri) => {
      const cell = cells[i].get(row.key);
      if (cell === undefined) return;
      const ry = bodyTop + ri * ROW_H;
      const hot = diffs[i]?.has(row.key) ?? false;
      if (hot) {
        col.push(
          <rect
            key={`c${ri}`}
            x={r(cx + 2)}
            y={ry + 2}
            width={r(w - 4)}
            height={ROW_H - 4}
            rx={3}
            fill={theme.changed}
            stroke={theme.changedLine}
          />,
        );
      }
      col.push(
        <Label key={`v${ri}`} x={r(cx + 6)} y={ry + 15} font={CELL} fill={hot || i === 0 ? theme.ink : theme.faint}>
          {truncate(cell.text, CELL, w - 12)}
        </Label>,
      );
    });
    parts.push(
      <g
        key={`col${i}`}
        onClick={onSelect ? () => onSelect(i) : undefined}
        style={onSelect ? { cursor: "pointer" } : undefined}
      >
        <title>{i === 0 ? "initial state" : `${i}. ${step.text}`}</title>
        <rect x={r(cx)} y={top} width={r(w)} height={r(bodyBottom - top)} fill="transparent" />
        {col}
        <path d={`M ${r(cx)} ${top} V ${bodyBottom}`} stroke={theme.line} />
      </g>,
    );
  });
  parts.push(
    <path key="hr" d={`M ${PAD} ${bodyTop} H ${r(tableRight)}`} stroke={theme.line} />,
    <rect
      key="box"
      x={PAD}
      y={top}
      width={r(tableRight - PAD)}
      height={r(bodyBottom - top)}
      fill="none"
      stroke={theme.line}
      rx={4}
    />,
  );
  if (loop !== null && steps.length > 0) {
    const last = steps.length - 1;
    const x1 = colX[last] + colW[last] / 2;
    const x2 = colX[loop] + colW[loop] / 2;
    const ly = top - 8;
    parts.push(
      <path
        key="loop"
        d={`M ${r(x1)} ${top - 2} C ${r(x1)} ${ly - 18} ${r(x2)} ${ly - 18} ${r(x2)} ${top - 2}`}
        fill="none"
        stroke={theme.fail}
        strokeWidth={1.5}
        markerEnd={arrowUrl(idPrefix, "fail")}
      />,
      <Label key="loopl" x={r((x1 + x2) / 2)} y={ly - 16} font={{ kind: "sans", size: 11 }} fill={theme.fail} anchor="middle">
        repeats forever
      </Label>,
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
        {truncate(title, TITLE, Math.max(300, width - PAD * 2))}
      </Label>
      {parts}
    </Frame>
  );
}
