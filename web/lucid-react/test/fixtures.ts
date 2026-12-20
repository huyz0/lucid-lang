import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import type { LucidDocument } from "../src/types";

const dir = join(import.meta.dirname, "fixtures");

/** Every fixture written by the checker's JSON golden test, by name. */
export const fixtures: [string, LucidDocument][] = readdirSync(dir)
  .filter((f) => f.endsWith(".json"))
  .sort()
  .map((f) => [f.replace(/\.json$/, ""), JSON.parse(readFileSync(join(dir, f), "utf8")) as LucidDocument]);

export function fixture(name: string): LucidDocument {
  const found = fixtures.find(([n]) => n === name);
  if (!found) throw new Error(`no fixture ${name}`);
  return found[1];
}
