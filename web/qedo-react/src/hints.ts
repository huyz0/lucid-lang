import { colourOf } from "./theme.js";
import type { Model } from "./types.js";

/** How a `view` block asks for a value to be drawn. */
export interface Hint {
  widget: string;
  /** Colour per enum value name, from `colours {red: "#d33"}`. */
  colours: Record<string, string>;
  /** `edges from value to key`: the arrows point at the keys. */
  reverse?: boolean;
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
 * The hint for a name: a global, a channel, an actor, or `Actor.var`, with the
 * colours of its type. A hint on an actor also applies to its variables. A
 * colour rule and a shape rule for one name are both kept.
 */
export function hintFor(model: Model, name: string, type: string | null = null): Hint | null {
  const actor = name.includes(".") ? name.slice(0, name.lastIndexOf(".")) : null;
  const rules = model.view.filter((h) => h.show === null);
  const named = (n: string | null) => rules.filter((h) => h.targets.some((t) => t.replace(/\s+/g, "") === n));
  const ofType = rules.filter((h) => h.types?.some((t) => type?.includes(t)));
  const shapes = [...named(actor), ...named(name)];
  if (ofType.length + shapes.length === 0) {
    return null;
  }
  // The name's own colours win, value by value, over its actor's and its type's.
  // No prototype, since a value may be called `constructor`.
  const hint: Hint = { widget: "", colours: Object.create(null) };
  for (const rules of [ofType, named(actor), named(name)]) {
    Object.assign(hint.colours, colours(rules.filter((h) => h.widget.includes("colours")).at(-1)?.options ?? {}));
  }
  // `chip colours` is a shape only where no other rule gives one.
  const shape = (
    shapes.filter((h) => !h.widget.includes("colours")).at(-1) ??
    shapes.filter((h) => h.widget[0] !== "colours" && h.widget[0] !== "state").at(-1)
  )?.widget;
  if (shape !== undefined) {
    hint.widget = WIDGETS[shape[0]] ?? shape[0] ?? "";
    if (hint.widget === "edges" && shape[1] === "from" && shape[2] === "value") {
      hint.reverse = true;
    }
  }
  return hint;
}

/** The colours that can be drawn; other names keep the default colour. */
function colours(options: Record<string, string>): Record<string, string> {
  return Object.fromEntries(
    Object.entries(options).flatMap(([value, name]) => {
      const hex = colourOf(name);
      return hex === null ? [] : [[value, hex]];
    }),
  );
}

/** `show name = expr` lines: names and expression text. */
export function shows(model: Model): { name: string; expr: string }[] {
  return model.view.flatMap((h) =>
    h.show === null || h.widget[0] === "group" || h.widget[0] === "colour"
      ? []
      : [{ name: h.targets[0], expr: h.show }],
  );
}
