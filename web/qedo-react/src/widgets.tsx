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

/** A value drawn at a size known before drawing. */
export interface Widget {
  w: number;
  h: number;
  draw: (x: number, y: number) => ReactNode;
}

/**
 * Picks a widget for a value: enums and booleans as coloured chips, ranges as
 * bars when the `view` block asks, collections as rows of cells, maps as small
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
        <rect x={r(x)} y={r(y + 2)} width={r(w)} height={18} rx={9} fill={fill} />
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
    const fill = v.k === "enum" ? (hint?.colours[s] ?? colourFor(s)) : null;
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
