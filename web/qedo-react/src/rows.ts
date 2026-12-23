import type { ActorState, Model, State, Value } from "./types.js";
import { same, show } from "./values.js";

/** One line of a state, as the timeline and state graph list them. */
export interface Row {
  /** Stable across steps: `g:x`, `m:open`, `a:P[1]:x`, `s:P[1]`, `c:net`, `v:total`. */
  key: string;
  label: string;
  group: "global" | "monitor" | "actor" | "step" | "channel" | "shown";
  /** The value, or null for a process position. */
  value: Value | null;
  text: string;
  /** Variable name, for hints: `x`, `P.x`, or the channel name. */
  hintName: string;
}

/** Where an actor copy is: its step, done, not started (pool) or crashed. */
export function position(model: Model, a: ActorState): string | null {
  const actor = model.actors[a.actor];
  if (!a.alive) {
    return "not started";
  }
  if (a.crashed) {
    return "crashed";
  }
  if (actor.process === null) {
    return null;
  }
  return a.done ? "done" : (a.at ?? "?");
}

/** Every visible part of a state, in a fixed order. */
export function rows(model: Model, state: State): Row[] {
  const out: Row[] = [];
  for (const [name, value] of Object.entries(state.globals)) {
    out.push({ key: `g:${name}`, label: name, group: "global", value, text: show(value), hintName: name });
  }
  for (const [name, value] of Object.entries(state.monitors)) {
    out.push({
      key: `m:${name}`,
      label: `${name} (monitor)`,
      group: "monitor",
      value,
      text: show(value),
      hintName: name,
    });
  }
  for (const a of state.actors) {
    const actor = model.actors[a.actor];
    const pos = position(model, a);
    if (pos !== null) {
      out.push({ key: `s:${a.copy}`, label: `${a.copy} at`, group: "step", value: null, text: pos, hintName: actor.name });
    }
    for (const [name, value] of Object.entries(a.vars)) {
      out.push({
        key: `a:${a.copy}:${name}`,
        label: `${a.copy}.${name}`,
        group: "actor",
        value,
        text: show(value),
        hintName: `${actor.name}.${name}`,
      });
    }
  }
  for (const q of state.channels) {
    const value: Value = { k: "list", items: q.messages };
    out.push({ key: `c:${q.name}`, label: q.name, group: "channel", value, text: show(value), hintName: q.channel });
  }
  for (const [name, value] of Object.entries(state.shown ?? {})) {
    out.push({ key: `v:${name}`, label: name, group: "shown", value, text: show(value), hintName: name });
  }
  return out;
}

/** Keys of the rows whose text differs between two states. */
export function changed(model: Model, prev: State | null, cur: State): Set<string> {
  const out = new Set<string>();
  if (prev === null) {
    return out;
  }
  const before = new Map(rows(model, prev).map((r) => [r.key, r]));
  for (const row of rows(model, cur)) {
    const old = before.get(row.key);
    if (old === undefined || old.text !== row.text || !same(old.value ?? undefined, row.value ?? undefined)) {
      out.add(row.key);
    }
  }
  return out;
}

/** The short name of a step: the action or step name, without the copy. */
export function stepName(model: Model, unit: number | null): string {
  if (unit === null) {
    return "stays here";
  }
  const u = model.units[unit];
  if (u.owner !== null && u.name.startsWith(`${u.owner}.`)) {
    return u.name.slice(u.owner.length + 1);
  }
  if (u.owner !== null && u.name.startsWith(`${u.owner} `)) {
    return u.name.slice(u.owner.length + 1);
  }
  return u.name;
}

/** The trace steps and results of a model that have a trace. */
export function traced(model: Model) {
  return model.check.results.filter((r) => r.trace !== null && r.trace.steps.length > 0);
}

/** A result's display name: `"name"` with its `for each` binding. */
export function resultLabel(name: string, binding: string): string {
  return binding === "" ? name : `${name} (for ${binding})`;
}
