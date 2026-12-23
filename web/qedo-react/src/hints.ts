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
  const named = (n: string) => rules.filter((h) => h.targets.some((t) => t.replace(/\s+/g, "") === n));
  const found = [
    ...rules.filter((h) => h.type !== undefined && type?.includes(h.type)),
    ...(actor === null ? [] : named(actor)),
    ...named(name),
  ];
  if (found.length === 0) {
    return null;
  }
  const hint: Hint = { widget: "", colours: {} };
  for (const h of found) {
    const word = h.widget[0] ?? "";
    if (h.widget.includes("colours")) {
      hint.colours = colours(h.options);
    }
    if (word !== "colours" && word !== "state") {
      hint.widget = WIDGETS[word] ?? word;
      if (word === "edges" && h.widget[1] === "from" && h.widget[2] === "value") {
        hint.reverse = true;
      } else {
        delete hint.reverse;
      }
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
