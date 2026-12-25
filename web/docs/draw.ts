// Draws the pictures in static/img/views from the models on docs/views.md.
// Build web/qedo-render first. With --check, it only compares them.
import { spawnSync } from "node:child_process";
import { mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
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
const render = (model: string, view: string, rule: string, step?: number) => {
  const run = spawnSync(
    process.execPath,
    [
      join(here, "../qedo-render/dist/bin.js"),
      model,
      ...["--view", view, ...(view === "model" ? [] : ["--property", rule])],
      ...(step === undefined ? [] : ["--step", String(step)]),
    ],
    { encoding: "utf8" },
  );
  if (run.status !== 0) throw Error(run.stderr || String(run.error));
  return run.stdout;
};

/** In the table of the lines, each one with "yes" for `qedo-render` changes the
 * drawing of a state, and each one with "no" changes nothing. */
const compareLines = () => {
  const drawn = new Map<string, string>();
  const draw = (block: string, view: string, step?: number) => {
    const key = `${block}|${view}|${step}`;
    if (!drawn.has(key)) {
      const file = join(folder, "line.qed");
      writeFileSync(file, `${everything}${block && `view:\n${block}`}`);
      drawn.set(key, render(file, view, "it gets empty", step));
    }
    return drawn.get(key);
  };
  let rows = 0;
  for (const [, line = "", works] of page.matchAll(
    /^\| \[.*?\| `(.+?)` +\| (?:yes|no) +\| (yes|no) +\|$/gm,
  )) {
    if (line.includes("…")) continue;
    const base = line.startsWith("show") ? "" : "    show eaten = 3 - jar\n";
    const block = `${base}    ${line}\n`;
    const changes = (view: string, step?: number) =>
      draw(base, view, step) !== draw(block, view, step);
    const state = [0, 1, 2, 3].some((step) => changes("state", step));
    const other = ["model", "sequence", "timeline", "graph"].filter((view) => changes(view));
    const expected = line.startsWith("show")
      ? ["timeline", "graph"] // In the graph, only the hidden text of a box changes.
      : line.startsWith("state when")
        ? ["graph"]
        : [];
    if (state !== (works === "yes") || other.join() !== expected.join())
      throw Error(`${line}: the state ${state ? "changes" : "stays"}, and so do: ${other}`);
    rows++;
  }
  if (rows < 10) throw Error("docs/views.md has no table of the lines");
};

const everything = `model "Everything"
type Light = red | green
var light: Light = red
var jar: 0..3 = 3
var likes: map 1..2 to 1..2 = {1: 2, 2: 1}
var board: map 1..3 to map 1..3 to 0..1 = map r in 1..3: map c in 1..3: 0
actor Kid count 3:
    var happy: bool = false
action Eat:
    when jar > 0
    jar -= 1
expect "it gets empty": possible jar == 0
`;

mkdirSync(out, { recursive: true });
const pictures = new Set<string>();
try {
  for (const [, picture = ""] of page.matchAll(/\]\(\/img\/views\/([\w-]+)\.svg\)/g)) {
    const kind = /-(model|sequence|timeline|graph)$/.exec(picture)?.[1];
    const model = models.get(kind ? picture.slice(0, -kind.length - 1) : picture);
    if (!model) throw Error(`docs/views.md has no model for ${picture}.svg`);
    const rule = /^expect "([^"]+)"/m.exec(readFileSync(model, "utf8"))?.[1] ?? "";
    const drawing = render(model, kind ?? "state", rule);
    const file = join(out, `${picture}.svg`);
    if (!check) writeFileSync(file, drawing);
    else if (readFileSync(file, "utf8") !== drawing)
      throw Error(`${picture}.svg is out of date: run node draw.ts`);
    pictures.add(`${picture}.svg`);
  }
  if (!pictures.size) throw Error("docs/views.md has no pictures");
  const unused = readdirSync(out).filter((file) => !pictures.has(file));
  if (unused.length) throw Error(`docs/views.md does not use ${unused}: delete it`);
  compareLines();
} finally {
  rmSync(folder, { recursive: true });
}
console.log(`${pictures.size} pictures ${check ? "are up to date" : "drawn"}`);
