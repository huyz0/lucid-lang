import { atIndex, required } from "./guards.ts";
import type * as T from "./types.ts";
import type { ParsedSpec } from "./machine.ts";
export interface Channel {
  kind: "channel";
  name: string;
  per: string;
  type: string;
  capacity: string;
  options: string[];
  line: number;
  end: number;
  height: number;
  width: number;
  items?: never;
}
export type SystemModel = ReturnType<typeof systemModel>;
export interface ActorMember {
  kind: string;
  line: number;
  end: number;
  head: string;
  label?: string;
  loop?: boolean;
  indent?: string;
  simple?: boolean;
  steps?: {
    preview: string;
    label: string;
    line: number;
    start: number;
    end: number;
  }[];
}
export interface Actor {
  kind: "actor";
  name: string;
  params: string;
  line: number;
  end: number;
  items: ActorMember[];
  indent: string;
  process?: ActorMember;
  height: number;
  width: number;
}
import { processName } from "./rename.ts";
// Line ranges are half-open. Keep the source, including comments and opaque
// members, as the authority instead of regenerating whole actor bodies.
export function systemModel(doc: ParsedSpec) {
  const { clean, top } = doc;
  const actors: Actor[] = [],
    channels: Channel[] = [],
    types = new Map<string, { line: number; body: string; end: number }>(),
    edges = [];
  const indent = (i: number) => clean[i]?.match(/^\s*/)?.[0] ?? "";
  const endOf = (start: number, limit: number) => {
    while (limit > start + 1 && !atIndex(clean, limit - 1)) limit--;
    return limit;
  };
  for (const [index, line] of top.entries()) {
    const end = endOf(line, top[index + 1] ?? clean.length);
    const s = atIndex(clean, line);
    const t = s.match(/^type\s+(\w+)\s*=\s*(.+)$/);
    if (t) types.set(atIndex(t, 1), { line, body: atIndex(t, 2), end });
    const c = s.match(
      /^channel\s+(\w+)(?:\s+per\s+(\w+))?\s*:\s*(\w+)\s+max\s+([^\s(]+)(?:\s*\((.*)\))?$/,
    );
    if (c)
      channels.push({
        kind: "channel",
        name: atIndex(c, 1),
        per: c[2] || "",
        type: atIndex(c, 3),
        capacity: atIndex(c, 4),
        options: c[5]?.split(/\s*,\s*/) || [],
        line,
        end,
        width: 204,
        height: 110,
      });
    const a = s.match(/^actor\s+(\w+)(.*?)\s*:$/);
    if (!a) continue;
    const actor: Actor = {
      width: 204,
      height: 90,
      kind: "actor",
      name: atIndex(a, 1),
      params: atIndex(a, 2).trim(),
      line,
      end,
      items: [],
      indent: "    ",
    };
    actors.push(actor);
    const body: number[] = [];
    for (let i = line + 1; i < end; i++) if (clean[i]) body.push(i);
    if (body.length) actor.indent = indent(atIndex(body, 0));
    const starts = body.filter(
      (i) => !doc.continuation.has(i) && indent(i) === actor.indent,
    );
    for (const [j, start] of starts.entries()) {
      const head = atIndex(clean, start).trim(),
        stop = endOf(start, starts[j + 1] ?? end);
      const kind = head.match(/^(\w+)/)?.[1] ?? "";
      const item: ActorMember = { kind, line: start, end: stop, head };
      actor.items.push(item);
      if (!/^process(?:\s*\(.*\))?\s*:$/.test(head)) continue;
      actor.process = item;
      const label = processName(atIndex(doc.lines, start));
      if (label) item.label = label;
      const inner = body.filter(
        (i) => i > start && i < stop && !doc.continuation.has(i),
      );
      item.loop =
        inner.length > 0 && clean[atIndex(inner, 0)]?.trim() === "loop:";
      if (item.loop) inner.shift();
      item.indent = inner.length
        ? indent(atIndex(inner, 0))
        : actor.indent + "    ";
      item.simple =
        inner.length > 0 &&
        inner.every(
          (i) =>
            indent(i).startsWith(required(item.indent, "item.indent")) &&
            (!/^\s*(then\b|loop:)/.test(atIndex(clean, i)) ||
              (/^\s*then\s+\w+$/.test(atIndex(clean, i)) &&
                indent(i) === item.indent)),
        );
      const breaks = inner.filter(
        (i) =>
          /^\s*then\s+\w+$/.test(atIndex(clean, i)) &&
          indent(i) === item.indent,
      );
      item.steps = inner.length
        ? [atIndex(inner, 0), ...breaks].map((i, k) => ({
            preview: clean[k ? i + 1 : i]?.trim() || "",
            label: k
              ? (atIndex(clean, i).trim().split(/\s+/)[1] ?? "")
              : "Start",
            line: i,
            start: k ? i + 1 : i,
            end: endOf(i, breaks[k] ?? stop),
          }))
        : [];
    }
    actor.height =
      90 +
      actor.items.reduce(
        (n, item) => n + 30 + (item.steps?.length || 0) * 51,
        0,
      );
  }
  for (const actor of actors) {
    for (const item of actor.items) {
      for (let line = item.line; line < item.end; line++) {
        const text = atIndex(clean, line).trim();
        const link =
          text.match(/^(send|broadcast)\s+(.+?)\s+on\s+(\w+)(.*)$/) ||
          text.match(/^(on|receive)\s+(.+?)\s+from\s+(\w+)(.*)$/);
        if (!link) continue;
        const [, verb, message, name, suffix = ""] = link;
        if (!verb || !message || !name) continue;
        const channel = channels.find((c) => c.name === name);
        if (!channel) continue;
        const sending = verb === "send" || verb === "broadcast";
        edges.push({
          from: sending ? actor.name : name,
          to: sending ? name : actor.name,
          actor,
          channel,
          item,
          line,
          verb,
          message,
          suffix,
          name: atIndex(message.split("("), 0),
        });
      }
    }
  }
  const nodes = [...actors, ...channels];
  for (const node of nodes) {
    const names =
      node.items?.flatMap((i) => [
        i.label || i.head.match(/^(?:var|action|def)\s+(\w+)/)?.[1] || "",
        ...(i.steps || []).map((step) => step.label),
      ]) || [];
    node.width = Math.max(
      204,
      110 + node.name.length * 10,
      ...names.map((x) => 78 + x.length * 8),
    );
  }
  return {
    system: true as const,
    name: "@system",
    actors,
    channels,
    types,
    edges,
    nodes,
    states: nodes.map((n) => n.name),
    node: (key: string) => nodes.find((n) => n.name === key),
  };
}

export function arrangeSystem(model: SystemModel, layout: T.Board) {
  const columns = [
    model.actors.filter((_, i) => i % 2 === 0),
    model.channels,
    model.actors.filter((_, i) => i % 2),
  ];
  let x = 0;
  const visible = columns.filter((c) => c.length);
  for (const [i, col] of visible.entries()) {
    const height = col.reduce((n, v) => n + v.height + 62, 0) - 62;
    let y = -height / 2;
    for (const node of col) {
      layout.points.set(node.name, { x, y: y + node.height / 2 });
      y += node.height + 62;
    }
    x +=
      84 +
      Math.max(...col.map((n) => n.width)) / 2 +
      Math.max(204, ...(visible[i + 1] || []).map((n) => n.width)) / 2;
  }
}

export function fitSystem(
  model: SystemModel,
  layout: T.Board,
  w: number,
  h: number,
) {
  if (!model.nodes.length) {
    Object.assign(layout, { x: w / 2, y: h / 2, z: 1 });
    return;
  }
  const bounds = model.nodes.map((n) => {
    const p = required(layout.points.get(n.name), "layout.points.get(n.name)");
    return [
      p.x - n.width / 2 - 2,
      p.x + n.width / 2 + 2,
      p.y - n.height / 2,
      p.y + n.height / 2,
    ];
  });
  const min = (i: number) => Math.min(...bounds.map((b) => atIndex(b, i))),
    max = (i: number) => Math.max(...bounds.map((b) => atIndex(b, i)));
  const z = Math.max(
    0.08,
    Math.min(1.2, (w - 36) / (max(1) - min(0)), (h - 64) / (max(3) - min(2))),
  );
  Object.assign(layout, {
    x: (w - z * (min(0) + max(1))) / 2,
    y: (h - 34 - z * (min(2) + max(3))) / 2,
    z,
  });
}
