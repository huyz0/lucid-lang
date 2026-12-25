// Draws the pictures in static/img/views from the models on docs/views.md.
// Build web/qedo-render first. With --check, it only compares them.
import { spawnSync } from "node:child_process";
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

const here = fileURLToPath(new URL(".", import.meta.url));
const out = join(here, "static/img/views");
const folder = mkdtempSync(join(tmpdir(), "qedo-views-"));
const check = process.argv.includes("--check");
const page = readFileSync(join(here, "docs/views.md"), "utf8");

/** The models by name. A picture is called like its model, with the kind of the
 * drawing behind it if it does not show a state. */
const models = new Map<string, string>();
for (const [, name = "", text = ""] of page.matchAll(
  /^```qedo title="([\w-]+)\.qed"\n([\s\S]*?)^```$/gm,
)) {
  models.set(name, join(folder, `${name}.qed`));
  writeFileSync(join(folder, `${name}.qed`), text);
}
mkdirSync(out, { recursive: true });
let count = 0;
for (const [, picture = ""] of page.matchAll(/\]\(\/img\/views\/([\w-]+)\.svg\)/g)) {
  const kind = /-(model|sequence|timeline|graph)$/.exec(picture)?.[1];
  const model = models.get(kind ? picture.slice(0, -kind.length - 1) : picture);
  if (!model) throw Error(`docs/views.md has no model for ${picture}.svg`);
  const text = readFileSync(model, "utf8");
  const rule = /^expect "([^"]+)"/m.exec(text)?.[1] ?? "";
  const run = spawnSync(
    process.execPath,
    [
      join(here, "../qedo-render/dist/bin.js"),
      model,
      ...["--view", kind ?? "state", ...(kind === "model" ? [] : ["--property", rule])],
    ],
    { encoding: "utf8" },
  );
  if (run.status !== 0) throw Error(run.stderr || String(run.error));
  const file = join(out, `${picture}.svg`);
  if (!check) writeFileSync(file, run.stdout);
  else if (readFileSync(file, "utf8") !== run.stdout)
    throw Error(`${picture}.svg is out of date: run node draw.ts`);
  count++;
}
rmSync(folder, { recursive: true });
if (!count) throw Error("docs/views.md has no pictures");
console.log(`${count} pictures ${check ? "are up to date" : "drawn"}`);
