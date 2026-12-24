/** A JSON value. */
export type Json = null | boolean | number | string | Json[] | { [key: string]: Json };

/**
 * Converts a value from code into the JSON Qedo reads (§8.5 of the spec):
 * a `Set` becomes an array, a `Map` an object (keys that are not strings are
 * written as their JSON text), `undefined` becomes `null` and a `bigint` a
 * number. Objects with `toJSON` are converted through it.
 */
export function toJson(value: unknown): Json {
  if (value == null) return null; // undefined too
  switch (typeof value) {
    case "boolean":
    case "number":
    case "string":
      return value;
    case "bigint":
      return Number(value);
    case "object":
      break;
    default:
      return null;
  }
  if (Array.isArray(value)) return value.map(toJson);
  if (value instanceof Set) return [...value].map(toJson);
  if (value instanceof Map) {
    const out: { [key: string]: Json } = {};
    for (const [k, v] of value) {
      // A number would round a large bigint.
      const key = typeof k === "bigint" ? String(k) : toJson(k);
      out[typeof key === "string" ? key : JSON.stringify(key)] = toJson(v);
    }
    return out;
  }
  const withJson = value as { toJSON?: () => unknown };
  if (typeof withJson.toJSON === "function") return toJson(withJson.toJSON());
  const out: { [key: string]: Json } = {};
  for (const [k, v] of Object.entries(value)) out[k] = toJson(v);
  return out;
}
