import type { ReactNode } from "react";
import type { Model, State, Value } from "./types.js";
import { hintFor } from "./hints.js";
import { changed, position } from "./rows.js";
import { Frame, Label, r, useIdPrefix } from "./svg.js";
import { measure, wrap, type Font } from "./text.js";
import { colourOf, theme } from "./theme.js";
import { widget, type Widget } from "./widgets.js";

const PAD = 20;
const TITLE: Font = { kind: "sans", size: 16, bold: true };
const CAPTION: Font = { kind: "sans", size: 12 };
const SECTION: Font = { kind: "sans", size: 10, bold: true };
const NAME: Font = { kind: "mono", size: 12 };
const HEAD: Font = { kind: "sans", size: 13, bold: true };
const MAX_WIDTH = 1000;
const CAPTION_WIDTH = 560;

export interface StateViewProps {
  model: Model;
  state: State;
  /** The state before, to highlight what changed. */
  prev?: State | null;
  /** A line under the title, such as the step that led here. */
  caption?: string;
  title?: string;
  className?: string;
}

interface Line {
  key: string;
  name: string;
  w: Widget;
}

function lineWidth(lines: Line[]): { nameW: number; w: number; h: number } {
  const nameW = Math.max(0, ...lines.map((l) => measure(l.name, NAME)));
  const w = nameW + 12 + Math.max(0, ...lines.map((l) => l.w.w));
  const h = lines.reduce((sum, l) => sum + l.w.h + 2, 0);
  return { nameW, w, h };
}

/**
 * Places boxes around an ellipse, the first at the top and the rest clockwise,
 * and grows it until no two boxes touch.
 */
function ring(boxes: { w: number; h: number }[]) {
  const w = Math.max(...boxes.map((b) => b.w));
  const h = Math.max(...boxes.map((b) => b.h));
  const angles = boxes.map((_, i) => (2 * Math.PI * i) / boxes.length - Math.PI / 2);
  const apart = (size: number) =>
    angles.every((a, i) =>
      angles
        .slice(0, i)
        .every(
          (b) =>
            size * Math.abs(Math.cos(a) - Math.cos(b)) >= 1.1 || size * Math.abs(Math.sin(a) - Math.sin(b)) >= 1.25,
        ),
    );
  let size = 1;
  while (!apart(size)) size += 0.05;
  const [rx, ry] = [size * w, size * h];
  return {
    w: 2 * rx + w,
    h: 2 * ry + h,
    rx,
    ry,
    at: boxes.map((b, i) => ({
      x: rx * (1 + Math.cos(angles[i])) + (w - b.w) / 2,
      y: ry * (1 + Math.sin(angles[i])) + (h - b.h) / 2,
    })),
  };
}

/**
 * One state drawn as panels: shared variables, the values of `show` lines,
 * monitors, a card per actor copy (with the step it is at), and the queue of
 * each channel. Values that
 * changed since `prev` are highlighted.
 */
export function StateView({ model, state, prev = null, caption, title = "State", className }: StateViewProps) {
  const idPrefix = useIdPrefix();
  const diff = changed(model, prev, state);
  const messageOf = new Map(model.channels.map((c) => [c.name, c.message]));
  const typeOf = new Map(model.globals.map((g) => [g.name, g.type]));
  const make = (key: string, name: string, value: Value, type: string | null, hintName: string): Line => ({
    key,
    name,
    w: widget(value, type, hintFor(model, hintName, type), 420),
  });

  const colour = state.colour === undefined ? null : colourOf(state.colour);
  const parts: ReactNode[] = [];
  let y = PAD + 20;
  let width = PAD * 2 + measure(title, TITLE);
  parts.push(
    <Label key="title" x={PAD} y={y} font={TITLE}>
      {title}
    </Label>,
  );
  if (caption) {
    for (const [i, line] of wrap(caption, CAPTION, CAPTION_WIDTH).slice(0, 3).entries()) {
      y += i === 0 ? 20 : 16;
      parts.push(
        <Label key={`caption${i}`} x={PAD} y={y} font={CAPTION} fill={theme.muted}>
          {line}
        </Label>,
      );
      width = Math.max(width, PAD * 2 + measure(line, CAPTION));
    }
  }
  y += 14;

  const section = (label: string, lines: Line[]) => {
    if (lines.length === 0) return;
    y += 18;
    parts.push(
      <Label key={`h-${label}`} x={PAD} y={y} font={SECTION} fill={theme.faint}>
        {label}
      </Label>,
    );
    y += 6;
    const size = lineWidth(lines);
    for (const l of lines) {
      if (diff.has(l.key)) {
        parts.push(
          <rect
            key={`c-${l.key}`}
            x={PAD - 4}
            y={r(y)}
            width={r(size.w + 8)}
            height={r(l.w.h + 2)}
            rx={4}
            fill={theme.changed}
            stroke={theme.changedLine}
          />,
        );
      }
      parts.push(
        <Label key={`n-${l.key}`} x={PAD + size.nameW} y={r(y + 16)} font={NAME} fill={theme.muted} anchor="end">
          {l.name}
        </Label>,
        <g key={`v-${l.key}`}>{l.w.draw(PAD + size.nameW + 12, y + 1)}</g>,
      );
      y += l.w.h + 2;
    }
    width = Math.max(width, PAD * 2 + size.w + 8);
  };

  section(
    "VARIABLES",
    Object.entries(state.globals).map(([n, v]) => make(`g:${n}`, n, v, typeOf.get(n) ?? null, n)),
  );
  section(
    "SHOWN",
    Object.entries(state.shown ?? {}).map(([n, v]) =>
      make(`v:${n}`, n, v, model.view.find((h) => h.show !== null && h.targets[0] === n && h.widget.length === 0)?.type ?? null, n),
    ),
  );
  section(
    "MONITORS",
    Object.entries(state.monitors).map(([n, v]) => make(`m:${n}`, n, v, null, n)),
  );

  // Actor copies as cards, in rows.
  const cards = state.actors.map((a) => {
    const actor = model.actors[a.actor];
    const types = new Map(actor.vars.map((v) => [v.name, v.type]));
    const lines = Object.entries(a.vars).map(([n, v]) =>
      make(`a:${a.copy}:${n}`, n, v, types.get(n) ?? null, `${actor.name}.${n}`),
    );
    const pos = position(model, a);
    const size = lineWidth(lines);
    const posW = pos === null ? 0 : measure(pos, { kind: "mono", size: 11 }) + 16;
    const w = Math.max(size.w, measure(a.copy, HEAD) + posW + 12) + 24;
    const h = 34 + size.h + (lines.length > 0 ? 8 : 0);
    return { a, lines, pos, size, w, h, posW };
  });
  if (cards.length > 0) {
    y += 18;
    parts.push(
      <Label key="h-actors" x={PAD} y={y} font={SECTION} fill={theme.faint}>
        ACTORS
      </Label>,
    );
    y += 8;
    // Where each card goes: the copies of an actor `as ring` in a circle, the others in rows.
    const at = new Map<(typeof cards)[number], { x: number; y: number }>();
    for (const [i, actor] of model.actors.entries()) {
      const copies = cards.filter((c) => c.a.actor === i);
      if (hintFor(model, actor.name)?.widget !== "ring" || copies.length < 3) continue;
      const circle = ring(copies);
      copies.forEach((c, k) => {
        at.set(c, { x: PAD + circle.at[k].x, y: y + circle.at[k].y });
      });
      parts.push(
        <ellipse
          key={`ring-${actor.name}`}
          cx={r(PAD + circle.w / 2)}
          cy={r(y + circle.h / 2)}
          rx={r(circle.rx)}
          ry={r(circle.ry)}
          fill="none"
          stroke={theme.line}
        />,
      );
      y += circle.h + 12;
      width = Math.max(width, circle.w + PAD * 2);
    }
    let x = PAD;
    let rowH = 0;
    for (const c of cards) {
      if (at.has(c)) continue;
      if (x > PAD && x + c.w > PAD + MAX_WIDTH) {
        x = PAD;
        y += rowH + 12;
        rowH = 0;
      }
      at.set(c, { x, y });
      x += c.w + 12;
      rowH = Math.max(rowH, c.h);
      width = Math.max(width, x - 12 + PAD);
    }
    y += rowH === 0 ? -12 : rowH;
    for (const c of cards) {
      const { x: cx, y: cy } = at.get(c)!;
      const posKey = `s:${c.a.copy}`;
      const dim = !c.a.alive || c.a.crashed;
      let ly = cy + 34;
      parts.push(
        <g key={`card-${c.a.copy}`} opacity={dim ? 0.55 : 1}>
          <rect x={r(cx)} y={r(cy)} width={r(c.w)} height={r(c.h)} rx={8} fill={theme.card} stroke={theme.line} />
          <Label x={cx + 12} y={cy + 21} font={HEAD}>
            {c.a.copy}
          </Label>
          {c.pos !== null && (
            <g>
              <rect
                x={r(cx + c.w - 12 - c.posW)}
                y={cy + 8}
                width={r(c.posW)}
                height={18}
                rx={9}
                fill={diff.has(posKey) ? theme.changed : c.a.crashed ? theme.failSoft : theme.accentSoft}
                stroke={diff.has(posKey) ? theme.changedLine : c.a.crashed ? theme.fail : theme.accent}
              />
              <Label
                x={r(cx + c.w - 12 - c.posW / 2)}
                y={cy + 21}
                font={{ kind: "mono", size: 11 }}
                anchor="middle"
              >
                {c.pos}
              </Label>
            </g>
          )}
          {c.lines.map((l) => {
            const top = ly;
            ly += l.w.h + 2;
            return (
              <g key={l.key}>
                {diff.has(l.key) && (
                  <rect
                    x={cx + 6}
                    y={r(top)}
                    width={r(c.w - 12)}
                    height={r(l.w.h + 2)}
                    rx={4}
                    fill={theme.changed}
                    stroke={theme.changedLine}
                  />
                )}
                <Label x={r(cx + 12 + c.size.nameW)} y={r(top + 16)} font={NAME} fill={theme.muted} anchor="end">
                  {l.name}
                </Label>
                {l.w.draw(cx + 24 + c.size.nameW, top + 1)}
              </g>
            );
          })}
        </g>,
      );
    }
  }

  section(
    "CHANNELS",
    state.channels.map((q) => make(`c:${q.name}`, q.name, { k: "list", items: q.messages }, messageOf.get(q.channel) ?? null, q.channel)),
  );

  const height = y + PAD;
  return (
    <Frame width={width} height={height} title={caption ? `${title}: ${caption}` : title} idPrefix={idPrefix} className={className}>
      {colour !== null && <rect width={Math.ceil(width)} height={6} fill={colour} />}
      {parts}
    </Frame>
  );
}
