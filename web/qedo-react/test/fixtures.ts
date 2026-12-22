import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import type { QedoDocument } from "../src/types";

const dir = join(import.meta.dirname, "fixtures");

/** Every fixture written by the checker's JSON golden test, by name. */
export const fixtures: [string, QedoDocument][] = readdirSync(dir)
  .filter((f) => f.endsWith(".json"))
  .sort()
  .map((f) => [f.replace(/\.json$/, ""), JSON.parse(readFileSync(join(dir, f), "utf8")) as QedoDocument]);

export function fixture(name: string): QedoDocument {
  const found = fixtures.find(([n]) => n === name);
  if (!found) throw new Error(`no fixture ${name}`);
  return found[1];
}
