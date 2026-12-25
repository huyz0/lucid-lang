// Runs every example on the reference pages with the qedo command, and checks
// that each element has an explanation with an example. No browser is needed.
import { spawnSync } from "node:child_process";
import assert from "node:assert/strict";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { language } from "./pages.ts";
import { elements, reference } from "./reference.ts";

const docs = fileURLToPath(new URL("docs/", import.meta.url));
const qedo = process.env.QEDO ?? "qedo";
const folder = mkdtempSync(join(tmpdir(), "qedo-reference-"));
const path = join(folder, "example.qed");

const problems: string[] = [];
/** Notes a problem and goes on, so that one run shows all of them. */
const expect = (good: boolean, problem: string) => void (good || problems.push(problem));

/** What `qedo check` prints for a model, without the indentation of its lines. */
function check(source: string) {
  writeFileSync(path, source);
  const run = spawnSync(qedo, ["check", path], { encoding: "utf8" });
  if (run.error) throw run.error;
  const printed = `${run.stdout}\n${run.stderr}`;
  return { status: run.status, printed: printed.replace(/^ +/gm, "") };
}

type Block =
  | { kind: "heading"; id: string }
  | { kind: "code"; language: string; body: string }
  | { kind: "row"; write: string; get: string }
  | { kind: "prose" };

/** The parts of a page in order. */
function blocks(text: string): Block[] {
  const found: Block[] = [];
  let code: { language: string; body: string } | null = null;
  let values = false;
  for (const line of text.replace(/^---\n[\s\S]*?\n---\n/, "").split("\n")) {
    const fence = /^```(\w*)/.exec(line);
    if (code) {
      if (fence) {
        found.push({ kind: "code", ...code });
        code = null;
      } else code.body += line + "\n";
      continue;
    }
    if (fence) {
      code = { language: fence[1] ?? "", body: "" };
      continue;
    }
    if (/^##+ /.test(line)) {
      const id = /\{#([\w-]+)\}$/.exec(line)?.[1];
      assert.ok(id, `Give this heading an anchor of its own: ${line}`);
      found.push({ kind: "heading", id });
    } else if (line.startsWith("|")) {
      // A `|` inside of a cell is written `\|`.
      const cells = line.split(/(?<!\\)\|/).slice(1, -1);
      const [write = "", get = ""] = cells.map((cell) => cell.trim().replaceAll("\\|", "|"));
      if (/^-+$/.test(write)) continue;
      if (write === "Write" && get === "You get") values = true;
      else if (values) found.push({ kind: "row", write, get });
    } else {
      values = false;
      if (/^\w/.test(line)) found.push({ kind: "prose" });
    }
  }
  assert.equal(code, null, "A code block does not end");
  return found;
}

const plain = (cell: string) => {
  const code = /^`` ?(.*?) ?``$|^`([^`]*)`$/.exec(cell);
  assert.ok(code, `Write only code in this cell: ${cell}`);
  return code[1] ?? code[2] ?? "";
};

/** Headings with prose and a tested example before the next heading. */
const explained = new Set<string>();
const places = new Set<string>();
const count = { models: 0, printed: 0, rows: 0 };
for (const page of reference) {
  const text = readFileSync(join(docs, page), "utf8").replaceAll("\r\n", "\n");
  let model = "",
    fragment = "",
    id = "",
    prose = false,
    mistake = "";
  const empty = 'model "Example"\n';
  let rows: { write: string; get: string }[] = [];
  /** Checks a table of values: each row is a rule about the first state. */
  const values = () => {
    if (!rows.length) return;
    const context = `${model || empty}\n${fragment}`;
    const good = rows.filter(({ get }) => !get.startsWith("error: "));
    const rules = good.map(
      ({ write, get }, i) => `expect "r${i}": (${plain(write)}) == ${plain(get)}`,
    );
    const quiet = /^check:/m.test(context) ? "" : "check:\n    deadlock off\n";
    const { printed } = check(`${context}\n${rules.join("\n")}\n${quiet}`);
    good.forEach(({ write, get }, i) =>
      expect(printed.includes(`✓ "r${i}" holds`), `${page}: ${write} is not ${get}\n${printed}`),
    );
    for (const { write, get } of rows.filter((row) => row.get.startsWith("error: "))) {
      const reason = get.slice("error: ".length).replaceAll("`", "");
      const { printed } = check(`${context}\nexpect "r": len([${plain(write)}]) == 1\n${quiet}`);
      expect(printed.replaceAll("`", "").includes(reason), `${page}: ${write}\n${printed}`);
    }
    count.rows += rows.length;
    rows = [];
    if (prose) explained.add(`${page.replace(/\.mdx?$/, "")}#${id}`);
  };
  for (const block of [...blocks(text), { kind: "heading", id: "" } as const]) {
    if (block.kind === "row") {
      rows.push(block);
      continue;
    }
    values();
    if (block.kind !== "prose" && !(block.kind === "code" && block.language === "text"))
      expect(!mistake, `${page}#${id}: show what Qedo says about this mistake`);
    if (block.kind === "heading") {
      // Each section stands on its own, also for its examples.
      [model, fragment, id, prose] = ["", "", block.id, false];
      places.add(`${page}#${id}`);
    } else if (block.kind === "prose") prose = true;
    else if (block.language === "qedo") {
      if (/^model "/m.test(block.body)) [model, fragment] = [block.body, ""];
      else fragment = block.body;
      const { status, printed } = check(`${model || empty}\n${fragment}`);
      expect(
        status === 0 || status === 1 || status === 3,
        `${page}#${id}:\n${block.body}${printed}`,
      );
      // An example with a mistake in it is only there to show the message.
      mistake = /^(Model error:|✗ no runtime errors)[^]*/m.exec(printed)?.[0] ?? "";
      count.models++;
      if (prose) explained.add(`${page.replace(/\.mdx?$/, "")}#${id}`);
    } else if (block.language === "text") {
      const { printed } = check(`${model || empty}\n${fragment}`);
      const wanted = block.body.replace(/^ +/gm, "").trim();
      expect(printed.includes(wanted), `${page}#${id}:\n${wanted}\nQedo prints:\n${printed}`);
      if (/error|has no/.test(wanted)) mistake = "";
      count.printed++;
    } else
      expect(false, `${page}#${id}: no test for a block of ${block.language || "no language"}`);
  }
}
rmSync(folder, { recursive: true });

for (const [element, place] of Object.entries(elements))
  expect(explained.has(place), `${element} has no explanation with an example at ${place}`);
for (const place of Object.values(language.replaced))
  expect(places.has(place), `Links lead to ${place}, which is gone`);

assert.equal(problems.length, 0, problems.join("\n\n"));
assert.ok(count.models >= 20 && count.printed >= 4 && count.rows >= 30, JSON.stringify(count));
console.log(
  `Reference tests passed (${count.models} examples, ${count.printed} results, ${count.rows} values)`,
);
