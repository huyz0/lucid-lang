import type { ReactNode } from "react";
import type { Channel, Model, State } from "./types.js";
import { layoutProcess, ProcessGraph, type ProcessLayout } from "./process.js";
import { position, resultLabel } from "./rows.js";
import { arrowUrl, Frame, Label, r, useIdPrefix } from "./svg.js";
import { measure, truncate, type Font } from "./text.js";
import { theme } from "./theme.js";
import { show } from "./values.js";
import { verdictStyle } from "./verdict.js";

const PAD = 20;
const CARD_PAD = 12;
const GAP = 24;
const MAX_ROW = 1100;
const TITLE: Font = { kind: "sans", size: 18, bold: true };
const HEAD: Font = { kind: "sans", size: 14, bold: true };
const SMALL: Font = { kind: "sans", size: 11 };
const SECTION: Font = { kind: "sans", size: 10, bold: true };
const CODE: Font = { kind: "mono", size: 12 };
const LINE = 17;
const RESULT: Font = { kind: "sans", size: 12 };

/** A block of a card: a small heading and lines of code, or a process graph. */
type Section =
  | { kind: "lines"; title: string; lines: string[] }
  | { kind: "process"; title: string; layout: ProcessLayout; here: Map<string, string[]> };

interface Card {
  /** Actor name, "" for the model's own state and actions. */
  key: string;
  title: string;
  badge: string;
  sections: Section[];
  x: number;
  y: number;
  w: number;
  h: number;
}

function sectionSize(s: Section, badgeRoom: number): { w: number; h: number } {
  if (s.kind === "lines") {
    return { w: Math.max(...s.lines.map((l) => measure(l, CODE)), measure(s.title, SECTION)), h: 16 + s.lines.length * LINE };
  }
  return { w: s.layout.width + badgeRoom, h: 18 + s.layout.height };
}

/** Names of an actor's actions and handlers, from the units of its first copy. */
function stepsOf(model: Model, owner: string | null): string[] {
  const out: string[] = [];
  for (const u of model.units) {
    if (u.owner !== owner || (u.kind !== "action" && u.kind !== "handler")) {
      continue;
    }
    const name = owner !== null && u.name.startsWith(`${owner}.`) ? u.name.slice(owner.length + 1) : u.name;
    const line = u.kind === "action" ? `action ${name}` : name;
    if (!out.includes(line)) {
      out.push(line);
    }
  }
  return out;
}

function channelText(c: Channel): string {
  const opts = [`max ${c.capacity}`];
  if (c.delivery === "reorder") opts.push("reorder");
  if (c.lossy) opts.push("lossy");
  if (c.duplicate) opts.push("duplicate");
  if (c.per_actor !== null) opts.push(`per ${c.per_actor}`);
  return opts.join(" · ");
}

export interface ModelDiagramProps {
  model: Model;
  /** Mark where each actor copy is in this state. */
  state?: State | null;
  /** Leave out the results list. */
  hideResults?: boolean;
  className?: string;
}

/**
 * The structure of a model: its variables, each actor with its variables,
 * process steps and actions, the channels between actors, and the results of
 * the check. With a `state`, each process step shows the copies that are at it.
 */
export function ModelDiagram({ model, state = null, hideResults = false, className }: ModelDiagramProps) {
  const idPrefix = useIdPrefix();
  const cards: Card[] = [];

  const topActions = stepsOf(model, null);
  if (model.globals.length > 0 || topActions.length > 0) {
    const sections: Section[] = [];
    if (model.globals.length > 0) {
      sections.push({ kind: "lines", title: "VARIABLES", lines: model.globals.map((g) => `${g.name}: ${g.type}`) });
    }
    if (topActions.length > 0) {
      sections.push({ kind: "lines", title: "ACTIONS", lines: topActions });
    }
    cards.push({ key: "", title: "shared", badge: "", sections, x: 0, y: 0, w: 0, h: 0 });
  }

  model.actors.forEach((a, ai) => {
    const sections: Section[] = [];
    if (a.vars.length > 0) {
      sections.push({
        kind: "lines",
        title: "VARIABLES",
        lines: a.vars.map((v) => (v.timer ? `timer ${v.name}: ${v.type}` : `${v.name}: ${v.type}`)),
      });
    }
    if (a.process !== null) {
      const here = new Map<string, string[]>();
      for (const s of state?.actors ?? []) {
        if (s.actor !== ai) continue;
        const pos = position(model, s);
        if (pos === null) continue;
        const short = a.copies.length === 1 ? "●" : s.copy.slice(a.name.length).replace(/^\[|\]$/g, "");
        here.set(pos, [...(here.get(pos) ?? []), short]);
      }
      sections.push({ kind: "process", title: "PROCESS", layout: layoutProcess(a.process), here });
    }
    const steps = stepsOf(model, a.copies[0] ?? null);
    if (steps.length > 0) {
      sections.push({ kind: "lines", title: "STEPS", lines: steps });
    }
    const badges: string[] = [];
    if (a.pool) badges.push(`pool of ${a.copies.length}`);
    else if (a.copies.length > 1) badges.push(`× ${a.copies.length}`);
    if (a.may_crash) badges.push("may crash");
    cards.push({ key: a.name, title: `actor ${a.name}`, badge: badges.join(" · "), sections, x: 0, y: 0, w: 0, h: 0 });
  });

  // Size the cards.
  const badgeRoom = state ? 60 : 0;
  for (const c of cards) {
    let w = measure(c.title, HEAD) + (c.badge ? measure(c.badge, SMALL) + 12 : 0);
    let h = 22;
    for (const s of c.sections) {
      const size = sectionSize(s, badgeRoom);
      w = Math.max(w, size.w);
      h += size.h + 8;
    }
    c.w = Math.max(140, w + CARD_PAD * 2);
    c.h = h + CARD_PAD;
  }

  // Place them in rows.
  const titleText = model.name === "" ? "Model" : model.name;
  const sweep = model.sweep.map((s) => `${s.name} = ${show(s.value)}`).join(", ");
  let y = PAD + 40 + (sweep ? 16 : 0);
  let x = PAD;
  let rowH = 0;
  let width = PAD * 2 + measure(titleText, TITLE);
  for (const c of cards) {
    if (x > PAD && x + c.w > PAD + MAX_ROW) {
      x = PAD;
      y += rowH + GAP;
      rowH = 0;
    }
    c.x = x;
    c.y = y;
    x += c.w + GAP;
    rowH = Math.max(rowH, c.h);
    width = Math.max(width, x - GAP + PAD);
  }
  y += rowH;

  // Channels: a row of boxes under the cards, each near the actors it joins.
  const cardOf = (actor: string) => cards.find((c) => c.key === actor) ?? cards[0];
  const chanRow = y + 40;
  const chans = model.channels.map((ch) => {
    const ends = [...ch.senders, ...ch.receivers].map(cardOf).filter((c) => c !== undefined);
    const centre = ends.length > 0 ? ends.reduce((sum, c) => sum + c.x + c.w / 2, 0) / ends.length : PAD;
    const detail = channelText(ch);
    const w = Math.max(measure(ch.name, { ...CODE, size: 13 }), measure(detail, SMALL)) + 24;
    return { ch, centre, w, x: 0, detail };
  });
  chans.sort((a, b) => a.centre - b.centre);
  let nextX = PAD;
  for (const c of chans) {
    c.x = Math.max(nextX, c.centre - c.w / 2);
    nextX = c.x + c.w + 16;
    width = Math.max(width, nextX - 16 + PAD);
  }

  // Arrows from senders to channels (solid) and from channels to receivers
  // (dashed). Each end gets its own point on the card's bottom edge and on the
  // channel's top edge, ordered left to right so arrows cross as little as
  // possible.
  interface Link {
    card: Card;
    chan: number;
    send: boolean;
    cx: number;
    kx: number;
  }
  const linkList: Link[] = [];
  chans.forEach((c, ci) => {
    const ends = [
      ...c.ch.senders.map((s) => ({ card: cardOf(s), send: true })),
      ...c.ch.receivers.map((s) => ({ card: cardOf(s), send: false })),
    ].sort((a, b) => a.card.x - b.card.x || Number(b.send) - Number(a.send));
    ends.forEach((e, k) => {
      linkList.push({ card: e.card, chan: ci, send: e.send, cx: c.x + (c.w * (k + 1)) / (ends.length + 1), kx: 0 });
    });
  });
  for (const card of cards) {
    const mine = linkList.filter((l) => l.card === card).sort((a, b) => a.cx - b.cx);
    mine.forEach((l, k) => {
      l.kx = card.x + (card.w * (k + 1)) / (mine.length + 1);
    });
  }
  const links: ReactNode[] = linkList.map((l, i) => {
    const cy = l.card.y + l.card.h;
    const d = l.send
      ? `M ${r(l.kx)} ${r(cy)} C ${r(l.kx)} ${r(cy + 24)} ${r(l.cx)} ${r(chanRow - 24)} ${r(l.cx)} ${r(chanRow - 1)}`
      : `M ${r(l.cx)} ${r(chanRow)} C ${r(l.cx)} ${r(chanRow - 24)} ${r(l.kx)} ${r(cy + 24)} ${r(l.kx)} ${r(cy + 1)}`;
    return (
      <path
        key={i}
        d={d}
        fill="none"
        stroke={l.send ? theme.accent : theme.muted}
        strokeWidth={1.4}
        strokeDasharray={l.send ? undefined : "4 3"}
        markerEnd={arrowUrl(idPrefix, l.send ? "accent" : "plain")}
      />
    );
  });
  const legendY = chanRow + 56;
  if (chans.length > 0) {
    y = legendY + 4;
  }

  // Results.
  const results = hideResults ? [] : model.check.results;
  const resultsY = y + GAP;
  if (results.length > 0) {
    for (const res of results) {
      const v = verdictStyle(res);
      const needed = PAD * 2 + 18 + measure(`${resultLabel(res.name, res.binding)} — ${v.summary}`, RESULT) + 4;
      width = Math.max(width, Math.min(needed, 900));
    }
    y = resultsY + 20 + results.length * 18;
  }
  const height = y + PAD;
  const resultWidth = width - PAD * 2;

  return (
    <Frame width={width} height={height} title={`Model: ${titleText}`} idPrefix={idPrefix} className={className}>
      <Label x={PAD} y={PAD + 18} font={TITLE}>
        {titleText}
      </Label>
      {sweep && (
        <Label x={PAD} y={PAD + 36} font={SMALL} fill={theme.muted}>
          {sweep}
        </Label>
      )}
      {cards.map((c) => (
        <CardView key={c.key || "(model)"} card={c} idPrefix={idPrefix} />
      ))}
      {links}
      {chans.map((c) => (
        <g key={c.ch.name}>
          <title>{`channel ${c.ch.name}: ${c.ch.message}`}</title>
          <rect x={r(c.x)} y={chanRow} width={r(c.w)} height={36} rx={6} fill={theme.accentSoft} stroke={theme.accent} />
          <Label x={r(c.x + c.w / 2)} y={chanRow + 15} font={{ ...CODE, size: 13 }} anchor="middle">
            {c.ch.name}
          </Label>
          <Label x={r(c.x + c.w / 2)} y={chanRow + 29} font={SMALL} fill={theme.muted} anchor="middle">
            {c.detail}
          </Label>
        </g>
      ))}
      {chans.length > 0 && (
        <g>
          <path d={`M ${PAD} ${legendY - 4} h 24`} stroke={theme.accent} strokeWidth={1.4} />
          <Label x={PAD + 30} y={legendY} font={SMALL} fill={theme.muted}>
            sends on
          </Label>
          <path
            d={`M ${PAD + 90} ${legendY - 4} h 24`}
            stroke={theme.muted}
            strokeWidth={1.4}
            strokeDasharray="4 3"
          />
          <Label x={PAD + 120} y={legendY} font={SMALL} fill={theme.muted}>
            receives from
          </Label>
        </g>
      )}
      {results.length > 0 && (
        <g>
          <Label x={PAD} y={resultsY + 10} font={SECTION} fill={theme.muted}>
            RESULTS
          </Label>
          {results.map((res, i) => {
            const v = verdictStyle(res);
            const ry = resultsY + 30 + i * 18;
            const label = resultLabel(res.name, res.binding);
            return (
              <g key={i}>
                <Label x={PAD} y={ry} font={{ ...SMALL, size: 12, bold: true }} fill={v.colour}>
                  {v.mark}
                </Label>
                <Label x={PAD + 18} y={ry} font={RESULT}>
                  {truncate(`${label} — ${v.summary}`, RESULT, resultWidth - 18)}
                </Label>
              </g>
            );
          })}
        </g>
      )}
    </Frame>
  );
}

function CardView({ card, idPrefix }: { card: Card; idPrefix: string }) {
  let y = card.y + 22 + CARD_PAD;
  const parts: ReactNode[] = [];
  card.sections.forEach((s, i) => {
    parts.push(
      <Label key={`t${i}`} x={card.x + CARD_PAD} y={y + 6} font={SECTION} fill={theme.faint}>
        {s.title}
      </Label>,
    );
    if (s.kind === "lines") {
      s.lines.forEach((line, j) => {
        parts.push(
          <Label key={`l${i}-${j}`} x={card.x + CARD_PAD} y={y + 22 + j * LINE} font={CODE}>
            {line}
          </Label>,
        );
      });
      y += 16 + s.lines.length * LINE + 8;
    } else {
      parts.push(
        <ProcessGraph
          key={`p${i}`}
          layout={s.layout}
          idPrefix={idPrefix}
          here={s.here}
          x={card.x + CARD_PAD}
          y={y + 14}
        />,
      );
      y += 18 + s.layout.height + 8;
    }
  });
  return (
    <g>
      <rect
        x={r(card.x)}
        y={r(card.y)}
        width={r(card.w)}
        height={r(card.h)}
        rx={8}
        fill={theme.card}
        stroke={theme.line}
        strokeWidth={1.2}
      />
      <path d={`M ${r(card.x)} ${r(card.y + 30)} H ${r(card.x + card.w)}`} stroke={theme.line} />
      <Label x={card.x + CARD_PAD} y={card.y + 20} font={HEAD}>
        {card.title}
      </Label>
      {card.badge && (
        <Label x={card.x + card.w - CARD_PAD} y={card.y + 20} font={SMALL} fill={theme.muted} anchor="end">
          {card.badge}
        </Label>
      )}
      {parts}
    </g>
  );
}
