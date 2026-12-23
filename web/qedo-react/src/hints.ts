import { colourOf } from "./theme.js";
import type { Model, ViewHint } from "./types.js";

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
 * The hint for a name: a global, a channel, an actor, or `Actor.var`. A
 * hint on an actor also applies to its variables. A colour rule and a shape
 * rule for one name are both kept. The colours of enum types come with every
 * name, since two types never share a value.
 */
export function hintFor(model: Model, name: string): Hint | null {
  const actor = name.includes(".") ? name.slice(0, name.lastIndexOf(".")) : null;
  const rules = model.view.filter((h) => h.show === null);
  const named = (n: string | null) => rules.filter((h) => h.targets.some((t) => t.replace(/\s+/g, "") === n));
  const ofTypes = rules.filter((h) => h.types !== undefined);
  if (ofTypes.length + named(actor).length + named(name).length === 0) {
    return null;
  }
  // The name's own colours win, value by value, over its actor's and over those of types.
  // No prototype, since a value may be called `constructor`.
  const hint: Hint = { widget: "", colours: Object.create(null) };
  // The last rule of each type counts.
  for (const [type, options] of new Map(ofTypes.flatMap((h) => h.types!.map((t) => [t, h.options] as const)))) {
    const values = type.slice(1, -1).split(", ");
    Object.assign(hint.colours, colours(Object.fromEntries(Object.entries(options).filter(([v]) => values.includes(v)))));
  }
  for (const rules of [named(actor), named(name)]) {
    Object.assign(hint.colours, colours(rules.filter((h) => h.widget.includes("colours")).at(-1)?.options ?? {}));
  }
  const shape = shapeOf(named(name)) ?? shapeOf(named(actor));
  if (shape !== undefined) {
    hint.widget = WIDGETS[shape[0]] ?? shape[0] ?? "";
    if (hint.widget === "edges" && shape[1] === "from" && shape[2] === "value") {
      hint.reverse = true;
    }
  }
  return hint;
}

/** The words of the last shape. `chip colours` is one only where no other rule gives a shape. */
function shapeOf(rules: ViewHint[]): string[] | undefined {
  const plain = rules.filter((h) => !h.widget.includes("colours"));
  return (plain.at(-1) ?? rules.filter((h) => h.widget[0] !== "colours" && h.widget[0] !== "state").at(-1))?.widget;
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
