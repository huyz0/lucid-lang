import type { ReactNode } from "react";
import type { Hint } from "./hints.js";
import type { Value } from "./types.js";
import { Label, r } from "./svg.js";
import { measure, truncate, type Font } from "./text.js";
import { colourFor, textOn, theme } from "./theme.js";
import { rangeOf, show } from "./values.js";

export const VALUE: Font = { kind: "mono", size: 12 };
const CHIP: Font = { kind: "mono", size: 11 };
const MAX_ITEMS = 8;
const ROW_H = 22;
/** Above these sizes, a map drawn as arrows and a grid fall back to the plain drawing. */
const MAX_NODES = 16;
const MAX_SIDE = 16;

/** A value drawn at a size known before drawing. */
export interface Widget {
  w: number;
  h: number;
  draw: (x: number, y: number) => ReactNode;
}

/**
 * Picks a widget for a value: enums and booleans as coloured chips, ranges as
 * bars and maps as arrows when the `view` block asks, collections as rows of cells, maps as small
 * tables, anything else as text. `y` is the top of the widget.
 */
export function widget(value: Value, type: string | null, hint: Hint | null, maxWidth = 360): Widget {
  const kind = hint?.widget ?? "";
  if (value.k === "enum" || value.k === "bool" || (kind === "chip" && value.k !== "list" && value.k !== "set")) {
    const text = show(value);
    const fill =
      hint?.colours[text] ??
      (value.k === "bool" ? (value.v ? theme.pass : theme.faint) : value.k === "enum" ? colourFor(text, type) : theme.accent);
    return chip(text, fill);
  }
  if (value.k === "int") {
    const range = type ? rangeOf(type) : null;
    if (kind === "bar" && range !== null) {
      return bar(value.v, range);
    }
  }
  if (kind === "grid") {
    const drawn = grid(value, hint);
    if (drawn !== null) return drawn;
  }
  if (kind === "edges" && value.k === "map" && value.entries.length > 0 && value.entries.length <= MAX_NODES) {
    return edges(value.entries, hint);
  }
  if ((value.k === "list" || value.k === "set" || value.k === "tuple") && kind !== "number") {
    return cells(value.items, value.k, hint, maxWidth);
  }
  if (value.k === "map" && value.entries.length > 0 && value.entries.length <= MAX_ITEMS) {
    return table(value.entries, hint, maxWidth);
  }
  return text(show(value), maxWidth);
}

export function text(s: string, maxWidth = 360, fill: string = theme.ink): Widget {
  const t = truncate(s, VALUE, maxWidth);
  return {
    w: measure(t, VALUE),
    h: ROW_H,
    draw: (x, y) => (
      <Label x={r(x)} y={r(y + 15)} font={VALUE} fill={fill}>
        {t}
      </Label>
    ),
  };
}

function chip(s: string, fill: string): Widget {
  const w = measure(s, CHIP) + 14;
  return {
    w,
    h: ROW_H,
    draw: (x, y) => (
      <g>
        <rect x={r(x)} y={r(y + 2)} width={r(w)} height={18} rx={9} fill={fill} stroke={fill === theme.panel ? theme.line : undefined} />
        <Label x={r(x + w / 2)} y={r(y + 15)} font={CHIP} fill={textOn(fill)} anchor="middle">
          {s}
        </Label>
      </g>
    ),
  };
}

function bar(v: number, [lo, hi]: [number, number]): Widget {
  const w = 120;
  const frac = hi > lo ? Math.min(1, Math.max(0, (v - lo) / (hi - lo))) : 0;
  const label = String(v);
  return {
    w: w + 8 + measure(label, VALUE),
    h: ROW_H,
    draw: (x, y) => (
      <g>
        <rect x={r(x)} y={r(y + 5)} width={w} height={12} rx={3} fill={theme.panel} stroke={theme.line} />
        <rect x={r(x)} y={r(y + 5)} width={r(w * frac)} height={12} rx={3} fill={theme.accent} />
        <Label x={r(x + w + 8)} y={r(y + 15)} font={VALUE}>
          {label}
        </Label>
      </g>
    ),
  };
}

function cells(items: Value[], k: "list" | "set" | "tuple", hint: Hint | null, maxWidth: number): Widget {
  const [open, close] = k === "list" ? ["[", "]"] : k === "set" ? ["{", "}"] : ["(", ")"];
  if (items.length === 0) {
    return text(`${open}${close}`, maxWidth, theme.muted);
  }
  const shown = items.slice(0, MAX_ITEMS);
  const parts: { s: string; w: number; fill: string | null }[] = shown.map((v) => {
    const s = truncate(show(v), CHIP, 160);
    const fill = v.k === "enum" ? (hint?.colours[v.v] ?? colourFor(v.v)) : null;
    return { s, w: measure(s, CHIP) + 12, fill };
  });
  if (items.length > shown.length) {
    parts.push({ s: `+${items.length - shown.length}`, w: 30, fill: null });
  }
  // Lay the cells out in lines no wider than maxWidth.
  const placed: { x: number; y: number; part: (typeof parts)[number] }[] = [];
  let cx = 0;
  let cy = 0;
  let w = 0;
  for (const part of parts) {
    if (cx > 0 && cx + part.w > maxWidth) {
      cx = 0;
      cy += ROW_H;
    }
    placed.push({ x: cx, y: cy, part });
    cx += part.w + 4;
    w = Math.max(w, cx - 4);
  }
  return {
    w,
    h: cy + ROW_H,
    draw: (x, y) => (
      <g>
        {placed.map(({ x: px, y: py, part }, i) => (
          <g key={i}>
            <rect
              x={r(x + px)}
              y={r(y + py + 2)}
              width={r(part.w)}
              height={18}
              rx={k === "set" ? 9 : 3}
              fill={part.fill ?? theme.card}
              stroke={part.fill ?? theme.line}
            />
            <Label
              x={r(x + px + part.w / 2)}
              y={r(y + py + 15)}
              font={CHIP}
              fill={part.fill ? textOn(part.fill) : theme.ink}
              anchor="middle"
            >
              {part.s}
            </Label>
          </g>
        ))}
      </g>
    ),
  };
}

function table(entries: [Value, Value][], hint: Hint | null, maxWidth: number): Widget {
  const keys = entries.map(([k]) => truncate(show(k), CHIP, 140));
  const kw = Math.max(...keys.map((k) => measure(k, CHIP))) + 12;
  const vals = entries.map(([, v]) => widget(v, null, hint, Math.max(60, maxWidth - kw - 8)));
  const vw = Math.max(...vals.map((v) => v.w));
  const heights = vals.map((v) => v.h);
  const h = heights.reduce((a, b) => a + b, 0);
  return {
    w: kw + 8 + vw,
    h,
    draw: (x, y) => {
      let ry = y;
      return (
        <g>
          <path d={`M ${r(x + kw)} ${r(y + 2)} V ${r(y + h - 2)}`} stroke={theme.line} />
          {entries.map((_, i) => {
            const top = ry;
            ry += heights[i];
            return (
              <g key={i}>
                <Label x={r(x + kw - 6)} y={r(top + 15)} font={CHIP} fill={theme.muted} anchor="end">
                  {keys[i]}
                </Label>
                {vals[i].draw(x + kw + 8, top)}
              </g>
            );
          })}
        </g>
      );
    },
  };
}

function distinct(values: Value[]): Value[] {
  return [...new Map(values.map((v) => [show(v), v])).values()];
}

/** The cells of a row with the column of each, or null if the value is not a row. */
function inside(v: Value): [Value, Value][] | null {
  if (v.k === "map") return v.entries;
  return v.k === "list" || v.k === "tuple" ? v.items.map((x, i) => [{ k: "int", v: i }, x]) : null;
}

/** The columns of all rows in one order: numbers by size, others as the rows have them. */
function columns(rows: Value[][]): Value[] {
  const all: Value[] = [];
  const at = (v: Value) => all.findIndex((x) => show(x) === show(v));
  for (const row of rows) {
    // From the end, so a new column goes before the next one that is known.
    let next = all.length;
    for (const v of [...row].reverse()) {
      if (at(v) < 0) all.splice(next, 0, v);
      next = at(v);
    }
  }
  return all.every((v) => v.k === "int") ? all.sort((a, b) => Number(show(a)) - Number(show(b))) : all;
}

/** The cells of a list or map of lists or maps, or of a map from pairs `(row, column)`. */
function sides(value: Value): (Value | null)[][] | null {
  const rows = new Map<string, [Value, Value][]>();
  const pairs = value.k === "map" ? value.entries.map(([k]) => (k.k === "tuple" ? k.items : [])) : [];
  if (value.k === "map" && pairs.every((p) => p.length === 2)) {
    pairs.forEach(([row, col], i) => {
      const key = show(row);
      rows.set(key, [...(rows.get(key) ?? []), [col, value.entries[i][1]]]);
    });
  } else {
    for (const [k, v] of inside(value) ?? []) {
      const row = inside(v);
      if (row === null) return null;
      rows.set(show(k), row);
    }
  }
  const cols = columns([...rows.values()].map((row) => row.map(([col]) => col)));
  return [...rows.values()].map((row) => {
    const cells = new Map(row.map(([col, v]) => [show(col), v]));
    return cols.map((col) => cells.get(show(col)) ?? null);
  });
}

/** Cells of one size in rows and columns, or null if the value has no such shape. */
function grid(value: Value, hint: Hint | null): Widget | null {
  const rows = sides(value);
  const across = rows?.[0]?.length ?? 0;
  if (rows === null || across === 0 || across > MAX_SIDE || rows.length > MAX_SIDE) {
    return null;
  }
  const labels = rows.map((row) => row.map((v) => (v === null || v.k === "none" ? "" : truncate(show(v), CHIP, 90))));
  const cell = Math.max(ROW_H, ...labels.flat().map((s) => measure(s, CHIP) + 10));
  return {
    w: across * cell,
    h: rows.length * ROW_H + 4,
    draw: (x, y) => (
      <g>
        {rows.flatMap((row, i) =>
          row.map((v, j) => {
            const fill = v?.k === "enum" ? (hint?.colours[v.v] ?? colourFor(v.v)) : v === null ? undefined : hint?.colours[show(v)];
            return (
              <g key={`${i},${j}`}>
                <rect
                  x={r(x + j * cell)}
                  y={r(y + 2 + i * ROW_H)}
                  width={r(cell)}
                  height={ROW_H}
                  fill={fill ?? theme.card}
                  stroke={theme.line}
                />
                <Label
                  x={r(x + (j + 0.5) * cell)}
                  y={r(y + 17 + i * ROW_H)}
                  font={CHIP}
                  fill={fill ? textOn(fill) : theme.ink}
                  anchor="middle"
                >
                  {labels[i][j]}
                </Label>
              </g>
            );
          }),
        )}
      </g>
    ),
  };
}

/** A map as arrows from its keys to its values: a set or list gets one arrow per item, `none` gets none. */
function edges(entries: [Value, Value][], hint: Hint | null): Widget {
  const GAP = 56;
  const ends = (v: Value) => (v.k === "none" ? [] : v.k === "set" || v.k === "list" ? v.items : [v]);
  const right = distinct(entries.flatMap(([, v]) => ends(v)));
  const at = new Map(right.map((v, i) => [show(v), i]));
  const boxes = (values: Value[]) => {
    const drawn = values.map((v) => {
      const s = show(v);
      const fill = hint?.colours[s] ?? (v.k === "enum" ? colourFor(s) : theme.panel);
      return chip(truncate(s, CHIP, 140), fill);
    });
    return { drawn, w: Math.max(0, ...drawn.map((d) => d.w)) };
  };
  const keys = boxes(entries.map(([k]) => k));
  const values = boxes(right);
  const h = Math.max(entries.length, right.length) * ROW_H;
  const topOf = (count: number, i: number) => (h - count * ROW_H) / 2 + i * ROW_H;
  const x2 = keys.w + GAP;
  return {
    w: right.length === 0 ? keys.w : x2 + values.w,
    h,
    draw: (x, y) => (
      <g>
        {entries.flatMap(([, v], i) =>
          ends(v).map((end, k) => {
            const from = [x + keys.w + 3, y + topOf(entries.length, i) + ROW_H / 2];
            const to = [x + x2 - 3, y + topOf(right.length, at.get(show(end))!) + ROW_H / 2];
            const [a, b] = hint?.reverse ? [to, from] : [from, to];
            return <path key={`${i},${k}`} d={arrow(a, b)} fill="none" stroke={theme.muted} strokeWidth={1.3} />;
          }),
        )}
        {keys.drawn.map((d, i) => (
          <g key={`k${i}`}>{d.draw(x + keys.w - d.w, y + topOf(entries.length, i))}</g>
        ))}
        {values.drawn.map((d, i) => (
          <g key={`v${i}`}>{d.draw(x + x2, y + topOf(right.length, i))}</g>
        ))}
      </g>
    ),
  };
}

/** A line from `a` to `b` with an open head at `b`. */
function arrow([ax, ay]: number[], [bx, by]: number[]): string {
  const angle = Math.atan2(by - ay, bx - ax);
  const side = (turn: number) => `${r(bx - 6 * Math.cos(angle + turn))} ${r(by - 6 * Math.sin(angle + turn))}`;
  return `M ${r(ax)} ${r(ay)} L ${r(bx)} ${r(by)} M ${side(0.5)} L ${r(bx)} ${r(by)} L ${side(-0.5)}`;
}
