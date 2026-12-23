import type { Model } from "./types.js";

/** How a `view` block asks for a value to be drawn. */
export interface Hint {
  widget: string;
  /** Colour per enum value name, from `colours {red: "#d33"}`. */
  colours: Record<string, string>;
}

const WIDGETS: Record<string, string> = {
  bar: "bar",
  bars: "bar",
  chip: "chip",
  chips: "chip",
  number: "number",
  numbers: "number",
  table: "table",
  list: "list",
  queue: "queue",
  card: "card",
  cards: "card",
  grid: "grid",
  ring: "ring",
  edges: "edges",
};

/**
 * The hint for a name: a global, a channel, an actor, or `Actor.var`.
 * A hint on an actor also applies to its variables.
 */
export function hintFor(model: Model, name: string): Hint | null {
  const actor = name.includes(".") ? name.slice(0, name.lastIndexOf(".")) : null;
  let found: Hint | null = null;
  for (const h of model.view) {
    if (h.show !== null) {
      continue;
    }
    const targets = h.targets.map((t) => t.replace(/\s+/g, ""));
    if (targets.includes(name) || (actor !== null && found === null && targets.includes(actor))) {
      found = { widget: WIDGETS[h.widget[0]] ?? h.widget[0] ?? "", colours: { ...h.options } };
    }
  }
  return found;
}

/** `show name = expr` lines: names and expression text. */
export function shows(model: Model): { name: string; expr: string }[] {
  return model.view.flatMap((h) =>
    h.show === null || h.widget[0] === "group" || h.widget[0] === "colour"
      ? []
      : [{ name: h.targets[0], expr: h.show }],
  );
}
