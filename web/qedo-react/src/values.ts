import type { Value } from "./types.js";

/** A value written as in a model, the same way the checker prints it. */
export function show(v: Value): string {
  switch (v.k) {
    case "bool":
      return v.v ? "true" : "false";
    case "int":
      return String(v.v);
    case "none":
      return "none";
    case "enum":
    case "actor":
      return v.v;
    case "variant":
      return `${v.v}(${v.fields.map((f) => (f.name === "" ? "" : `${f.name}: `) + show(f.value)).join(", ")})`;
    case "tuple":
      return `(${v.items.map(show).join(", ")}${v.items.length === 1 ? "," : ""})`;
    case "record":
      return `{ ${v.fields.map((f) => `${f.name}: ${show(f.value)}`).join(", ")} }`;
    case "set":
      return `{${v.items.map(show).join(", ")}}`;
    case "list":
      return `[${v.items.map(show).join(", ")}]`;
    case "map":
      return `{${v.entries.map(([k, x]) => `${show(k)}: ${show(x)}`).join(", ")}}`;
  }
}

/** Whether two values are equal. Sets and maps are ordered in the document. */
export function same(a: Value | undefined, b: Value | undefined): boolean {
  return JSON.stringify(a) === JSON.stringify(b);
}

/** `lo..hi` from a range type such as `0..100`, else null. */
export function rangeOf(type: string): [number, number] | null {
  const m = /^(-?\d+)\.\.(-?\d+)$/.exec(type.trim());
  return m ? [Number(m[1]), Number(m[2])] : null;
}
