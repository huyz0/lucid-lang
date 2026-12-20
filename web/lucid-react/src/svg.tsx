import { useId, type ReactNode } from "react";
import { MONO, SANS, type Font } from "./text.js";
import { theme } from "./theme.js";

/** A prefix for ids inside one drawing, safe in `url(#…)`. */
export function useIdPrefix(): string {
  return "l" + useId().replace(/[^A-Za-z0-9_-]/g, "");
}

export interface FrameProps {
  width: number;
  height: number;
  /** Read by screen readers and shown as the image title. */
  title: string;
  idPrefix: string;
  children?: ReactNode;
  className?: string;
}

/**
 * The root of every drawing: a standalone SVG (it has its own namespace and
 * size, so it can be saved as a file) with a white background and the arrow
 * markers the views use.
 */
export function Frame({ width, height, title, idPrefix, children, className }: FrameProps) {
  const w = Math.ceil(width);
  const h = Math.ceil(height);
  return (
    <svg
      xmlns="http://www.w3.org/2000/svg"
      width={w}
      height={h}
      viewBox={`0 0 ${w} ${h}`}
      role="img"
      aria-label={title}
      className={className}
      fontFamily={SANS}
    >
      <title>{title}</title>
      <defs>
        <Marker id={`${idPrefix}-arrow`} colour={theme.muted} />
        <Marker id={`${idPrefix}-arrow-accent`} colour={theme.accent} />
        <Marker id={`${idPrefix}-arrow-fail`} colour={theme.fail} />
      </defs>
      <rect width={w} height={h} fill={theme.background} />
      {children}
    </svg>
  );
}

function Marker({ id, colour }: { id: string; colour: string }) {
  return (
    <marker
      id={id}
      viewBox="0 0 10 10"
      refX="9"
      refY="5"
      markerWidth="8"
      markerHeight="8"
      markerUnits="userSpaceOnUse"
      orient="auto-start-reverse"
    >
      <path d="M 0 0 L 10 5 L 0 10 z" fill={colour} />
    </marker>
  );
}

export type ArrowColour = "plain" | "accent" | "fail";

export function arrowUrl(idPrefix: string, colour: ArrowColour = "plain"): string {
  const suffix = colour === "plain" ? "" : `-${colour}`;
  return `url(#${idPrefix}-arrow${suffix})`;
}

export interface LabelProps {
  x: number;
  y: number;
  font: Font;
  fill?: string;
  anchor?: "start" | "middle" | "end";
  /** Draw a white outline under the text so it reads over lines. */
  halo?: boolean;
  children: ReactNode;
}

/** Text placed by its baseline. */
export function Label({ x, y, font, fill = theme.ink, anchor = "start", halo = false, children }: LabelProps) {
  return (
    <text
      x={x}
      y={y}
      fontFamily={font.kind === "mono" ? MONO : SANS}
      fontSize={font.size}
      fontWeight={font.bold ? 700 : 400}
      fill={fill}
      textAnchor={anchor}
      stroke={halo ? theme.background : undefined}
      strokeWidth={halo ? 4 : undefined}
      strokeLinejoin={halo ? "round" : undefined}
      paintOrder={halo ? "stroke" : undefined}
    >
      {children}
    </text>
  );
}

/** Rounds coordinates so the SVG text stays short and stable. */
export function r(n: number): number {
  return Math.round(n * 10) / 10;
}
