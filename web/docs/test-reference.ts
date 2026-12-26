// Runs every example on the reference pages with the qedo command, and checks
// that each element has an explanation with an example. No browser is needed.
import { spawnSync } from "node:child_process";
import assert from "node:assert/strict";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { language, written } from "./pages.ts";
import {
  elements,
  events,
  jar,
  keywords,
  lists,
  mistakes,
  names,
  reference,
  start,
  words,
} from "./reference.ts";

const here = fileURLToPath(new URL(".", import.meta.url));
const qedo = process.env.QEDO ?? "qedo";
const folder = mkdtempSync(join(tmpdir(), "qedo-reference-"));
const read = (path: string) => readFileSync(join(here, path), "utf8").replaceAll("\r\n", "\n");

const { stdout, stderr } = spawnSync(qedo, ["--help"], { encoding: "utf8" });
const help = stdout + stderr;

const problems: string[] = [];
/** Notes a problem and goes on, so that one run shows all of them. */
const expect = (good: boolean, problem: string) => void (good || problems.push(problem));

/** Everything that was printed so far, in general words. */
let outputs = "";
const general = (text: string) =>
  text
    .replace(/\d+/g, "1")
    .replace(/ steps\b/g, " step")
    .replace(/ from \w+/g, " from x");

/** What a page says that Qedo prints in some example. */
const promised: string[] = [];

/** The models with a mistake that a page shows. */
const shown = new Set<string>();

/** What `qedo check` prints for a model: its lines, without indentation. */
function check(source: string) {
  const path = join(folder, "example.qed");
  writeFileSync(path, source);
  const run = spawnSync(qedo, ["check", path], { encoding: "utf8" });
  if (run.error) throw run.error;
  assert.ok([0, 1, 2, 3].includes(run.status ?? -1), `qedo stopped\n${run.stderr}\n${source}`);
  const printed = `\n${run.stdout}\n${run.stderr}\n`.replace(/\n +/g, "\n");
  outputs += general(printed);
  return { compiles: run.status !== 2, printed };
}

/** What `qedo verify` prints for a log of the model. */
function verify(model: string, name: string, log: string, ...options: string[]) {
  writeFileSync(join(folder, "model.qed"), model);
  writeFileSync(join(folder, name), log);
  const run = spawnSync(qedo, ["verify", ...options, "model.qed", name], {
    cwd: folder,
    encoding: "utf8",
  });
  if (run.error) throw run.error;
  // The notes come first, on the other channel.
  const printed = `\n${run.stderr}${run.stdout}`.replace(/\n +/g, "\n");
  outputs += general(printed);
  return { conforms: run.status === 0, printed };
}

/** The tests that `qedo tests` writes for the model. */
function tests(model: string, ...options: string[]): unknown[] {
  writeFileSync(join(folder, "model.qed"), model);
  const path = join(folder, "model.qed");
  const run = spawnSync(qedo, ["tests", path, ...options], { encoding: "utf8" });
  assert.equal(run.status, 0, run.stderr);
  return JSON.parse(run.stdout).tests;
}

/** What commands print that this test cannot run. test.ts compares the first with
 * the examples in five languages. */
const quoted = ["docs/workflows/find-a-race.mdx", "../../skills/qedo/references/conformance.md"]
  .map(read)
  .join("\n");

/** The cells of a line of a table. A `|` inside of a cell is written `\|`. */
const cells = (line: string) =>
  line
    .split(/(?<!\\)\|/)
    .slice(1, -1)
    .map((cell) => cell.trim().replaceAll("\\|", "|"));

type Block =
  | { kind: "heading"; id: string; main: boolean }
  | { kind: "code"; language: string; title: string; body: string }
  | { kind: "table"; head: string[]; rows: string[][] }
  | { kind: "prose" };

/** The parts of a page in order. */
function blocks(page: string, text: string): Block[] {
  const found: Block[] = [];
  const lines = text.replace(/^---\n[\s\S]*?\n---\n/, "").split("\n");
  for (let i = 0; i < lines.length; i++) {
    const line = lines[i] ?? "";
    const fence = /^```(\w*)(?: title="([\w-]+\.(?:qed|log|json))")?/.exec(line);
    if (fence) {
      const end = lines.indexOf("```", i + 1);
      assert.ok(end > 0, `${page}: a code block does not end`);
      const body = lines.slice(i + 1, end).join("\n") + "\n";
      found.push({ kind: "code", language: fence[1] ?? "", title: fence[2] ?? "", body });
      i = end;
      // Commands are not run.
      if (fence[1] === "sh") found.splice(-1, 1, { kind: "prose" });
    } else if (/^##+ /.test(line)) {
      const id = /\{#([\w-]+)\}$/.exec(line)?.[1] ?? "";
      expect(id !== "", `${page}: give this heading an anchor of its own: ${line}`);
      found.push({ kind: "heading", id, main: line.startsWith("## ") });
    } else if (line.startsWith("|")) {
      const rows = [];
      for (; lines[i]?.startsWith("|"); i++) rows.push(cells(lines[i] ?? ""));
      i--;
      const [head = [], , ...rest] = rows;
      found.push({ kind: "table", head, rows: rest });
    } else if (/^\s+(```|\|)/.test(line)) {
      expect(
        false,
        `${page}: examples and tables cannot be indented, or they are not tested: ${line}`,
      );
    } else if (/^[\w*`-]/.test(line)) found.push({ kind: "prose" });
  }
  return found;
}

/** The code in a cell, which may have words around it. */
const code = (cell = "") => {
  const spans = [...cell.matchAll(/`([^`]+)`/g)];
  expect(spans.length === 1, `Write one piece of code in this cell: ${cell}`);
  return spans[0]?.[1] ?? "";
};
const quiet = "check:\n    deadlock off\n";

/** The note about a rule that says nothing. */
const nothing = /^Note: .* holds only because/;

/** The things that Qedo complains about, each with the lines that belong to it. */
function complaints(printed: string) {
  const all = printed
    .split(/\n(?=✓|✗|\?|Model error|Never happened|Incomplete|\d+ reachable|All \d)/)
    .filter((part) => /^(✗|\?|Model error|Never happened|Incomplete)/.test(part));
  // Qedo stops at an error, so it is no news that later actions never happened.
  const stopped = all.some((part) => /^(✗ no runtime errors|Model error)/.test(part));
  const news = all.filter((part) => !stopped || !part.startsWith("Never happened"));
  return [...news, ...printed.split("\n").filter((line) => nothing.test(line))];
}

/** The list of words that cannot be names, as a page shows it. */
const reserved = Object.keys(keywords).sort().join();

/** Headings with prose and a tested example before the next heading, in any order. */
const explained = new Set<string>();
const places = new Set<string>();
/** Tables that must be there: with another heading, nobody would test them. */
const kinds = new Set<string>();
const count = { examples: 0, printed: 0, rows: 0 };
for (const page of reference) {
  let model = "",
    // The last model directly below a heading "##". Tables with rules in later
    // sections use it, if they have no model of their own.
    shared = "",
    main = false,
    fragment = "",
    place = "",
    prose = false,
    tested = false,
    // What Qedo complains about in the example, until the page shows it.
    open: string[] = [];
  // The log that the page showed last, until it shows what Qedo says about it.
  let log: { name: string; body: string } | undefined;
  const source = () => `${model || 'model "Example"\n'}\n${fragment}`;
  const note = () => prose && tested && explained.add(place);
  const tried = () => {
    tested = true;
    note();
  };

  /** What Qedo prints for the example. Without a step in it, a deadlock is no news. */
  const example = () => {
    const text = source();
    const still = !/^( *)(action|process|on)\b/m.test(text) && !/^check:/m.test(text);
    return check(still ? `${text}\n${quiet}` : text);
  };

  /** Each row is a rule about the first state. */
  const values = (rows: string[][]) => {
    const context = source();
    const end = /^check:/m.test(context) ? "" : quiet;
    const wrong = rows.filter(([, get]) => get?.startsWith("error: "));
    const good = rows.filter((row) => !wrong.includes(row));
    const rules = good.map(([write, get], i) => `expect "r${i}": (${code(write)}) == ${code(get)}`);
    const { printed } = check(`${context}\n${rules.join("\n")}\n${end}`);
    good.forEach(([write, get], i) =>
      expect(printed.includes(`\n✓ "r${i}" holds`), `${place}: ${write} is not ${get}\n${printed}`),
    );
    for (const [write, get] of wrong) {
      const { printed } = check(`${context}\nexpect "r": len([${code(write)}]) == 1\n${end}`);
      const whole = [`\n${code(get)}\n`, `\nerror: ${code(get)}\n`];
      expect(
        whole.some((line) => printed.replaceAll("`", "").includes(line)),
        `${place}: ${write} is not ${get}\n${printed}`,
      );
    }
  };

  /** Each row is a rule about the model of the section, or else the shared one. */
  const rules = (table: (string | undefined)[][], compile = false) => {
    const wrong = table.filter(([, result]) => result === "✗ error");
    const rows = table.filter((row) => !wrong.includes(row));
    const text = model || fragment ? source() : shared;
    const end = /^(done|check)\b/m.test(text) ? "" : quiet;
    const all = rows.map(([rule], i) => `expect "r${i}": ${code(rule)}`);
    const { printed } = check(`${text}\n${all.join("\n")}\n${end}`);
    for (const [rule] of wrong) {
      const { compiles } = check(`${text}\nexpect "r": ${code(rule)}\n${end}`);
      expect(!compiles, `${place}: ${rule} is no error`);
    }
    // A rule about something that never happens shows nothing.
    expect(compile || !printed.includes("holds only because"), `${place}:\n${printed}`);
    rows.forEach(([rule, result], i) => {
      if (compile) {
        expect(printed.includes(` "r${i}" `), `${place}: ${rule}\n${printed}`);
        return;
      }
      const [mark, word] = result?.split(" ") ?? [];
      const good = new RegExp(`\n${mark} "r${i}" (\\(for .*\\) )?${word}\\b`);
      expect(
        /^(✓ holds|✗ fails)$/.test(result ?? "") && good.test(printed),
        `${place}: ${rule} is not ${result}\n${printed}`,
      );
    });
  };

  /** Each row is a variable with that type and value. */
  const types = (head: string[], rows: string[][]) => {
    for (const row of rows) {
      const type = code(row[head.indexOf("Type")]);
      const value = code(row[head.indexOf("A value")]);
      const name = /^type (\w+) = /.exec(type)?.[1];
      const others = names.replace(new RegExp(`^type ${name} = .*$`, "m"), "");
      const variable = `var v: ${name ?? type} = ${value}\n`;
      const { compiles, printed } = check(
        `model "Row"\n${others}\n${name ? type : ""}\n${variable}\n${quiet}`,
      );
      expect(compiles && !/\nModel error:/.test(printed), `${place}: ${row}\n${printed}`);
    }
  };

  /** Each row is the message that Qedo prints for one of the models with a mistake. */
  const errors = (rows: string[][]) => {
    for (const [message, written] of rows) {
      const good = mistakes.filter(
        (model) =>
          model.includes(code(written)) &&
          check(`model "Mistake"${model}`)
            .printed.replaceAll("`", "")
            .replaceAll("\nerror: ", "\n")
            .includes(`\n${code(message)}\n`),
      );
      good.forEach((model) => shown.add(model));
      expect(good.length > 0, `${place}: no model with ${written} gives ${message}`);
    }
  };

  /** Each line compiles below `view:`. What it changes, `draw.ts` tries. */
  const drawings = (rows: string[][]) => {
    for (const [, line = ""] of rows) {
      if (line.includes("…")) continue;
      const text = `model "V"
type Light = red | green
var light: Light = red
var jar: 0..3 = 3
var likes: map Light to Light = {red: green, green: red}
var board: map 1..3 to map 1..3 to 0..1 = map r in 1..3: map c in 1..3: 0
actor Kid count 3
action Eat:
    jar = 0
view:
    show eaten = 3 - jar
    ${code(line)}
`;
      const { compiles, printed } = check(text.replace(/(    show eaten = 3 - jar\n)\1/, "$1"));
      expect(compiles, `${place}: ${line}\n${printed}`);
    }
  };

  /** Each value can stand in a log like this. */
  const logged = (rows: string[][]) => {
    kinds.add("values in a log");
    for (const [type, value, json] of rows) {
      const text = `model "L"\n${fragment}\nvar value: ${code(type)} = ${code(value)}\n`;
      const event = `{"qedo":{"init":true,"state":{"value":${code(json)}}}}\n`;
      const { conforms, printed } = verify(text, "value.log", event);
      expect(conforms, `${place}: ${value} in a log\n${printed}`);
    }
  };

  /** Each option gives as many tests as the last cell says. */
  const covers = (rows: string[][]) => {
    kinds.add("number of tests");
    for (const [option, , number = ""] of rows) {
      const more = number.endsWith("more") ? tests(shared).length : 0;
      const found = tests(shared, ...code(option).split(" ")).length - more;
      expect(found === parseInt(number), `${place}: ${option} gives ${found}, not ${number}`);
    }
  };

  /** Each setting works below `check:`. */
  const settings = (rows: string[][]) => {
    const model = "const Size = 2\nvar jar: 0..Size = Size\nvar eaten: int = 0\n";
    for (const [, setting] of rows) {
      const { compiles, printed } = check(`model "S"\n${model}check:\n    ${code(setting)}\n`);
      expect(compiles, `${place}: ${setting}\n${printed}`);
    }
  };

  for (const block of [...blocks(page, read(`docs/${page}`)), null]) {
    const answer = block?.kind === "code" && block.language === "text";
    if (log && !answer && block?.kind !== "prose") {
      expect(false, `${place}: show what Qedo says about ${log.name}`);
      log = undefined;
    }
    if (!answer && block?.kind !== "prose") {
      for (const part of open)
        expect(false, `${place}: show what Qedo says about this example:\n${fragment}${part}`);
      open = [];
    }
    if (block?.kind === "heading") {
      // Each section stands on its own, also for its examples.
      [model, fragment, prose, tested] = ["", "", false, false];
      main = block.main;
      place = `${page.replace(/\.mdx?$/, "")}#${block.id}`;
      places.add(place);
    } else if (block?.kind === "prose") {
      prose = true;
      note();
    } else if (block?.kind === "table") {
      const { head, rows } = block;
      if (head[0] === "Write" && head[1] === "You get") values(rows);
      else if (head[0] === "Rule" && head[1] === "Result") rules(rows);
      // Tables that show how to write something: each has to compile.
      else if (head[0] === "I want to say…" && head[1] === "Rule")
        rules(
          rows.filter(([, rule]) => rule?.startsWith("`")).map(([, rule]) => [rule]),
          true,
        );
      else if (head[0] === "Event")
        rules(rows.map(([event]) => [`\`never last step is ${code(event)}\``, "✗ fails"]));
      else if (head[0] === "Qedo says" && head[1] === "You may have written") errors(rows);
      else if (head[1] === "Setting") settings(rows);
      else if (head[1] === "Line in the block") drawings(rows);
      else if (head[0] === "Qedo prints" || head[0] === "Qedo says")
        for (const [cell = ""] of rows)
          for (const [, , words = ""] of cell.matchAll(/(`+) ?(.+?) ?\1(?!`)/g))
            promised.push(...words.split("…"));
      else if (head[2] === "In the log") logged(rows);
      else if (head[2] === "For the jar") covers(rows);
      else if (head.includes("Type") && head.includes("A value")) types(head, rows);
      else {
        expect(words.includes(head[0] ?? ""), `${place}: no test for a table with ${head}`);
        continue;
      }
      count.rows += rows.length;
      tried();
    } else if (answer && block.body.trim().split(/\s+/).join() === reserved) {
      tried();
    } else if (answer && log) {
      const { printed } = verify(source(), log.name, log.body);
      const text = `\n${block.body.replace(/^ +/gm, "").trim()}\n`;
      expect(printed === text, `${place}:${text}Qedo prints:\n${printed}`);
      log = undefined;
      count.printed++;
      tried();
    } else if (answer && quoted.includes(block.body)) {
      count.printed++;
    } else if (answer) {
      const { printed } = example();
      const text = `\n${block.body.replace(/^ +/gm, "").trim()}\n`;
      expect(printed.includes(text), `${place}:${text}Qedo prints:\n${printed}`);
      const [, rest = ""] = printed.split(text);
      expect(
        !/^.* could happen while this repeats/.test(rest),
        `${place}: the block stops before ${rest.split("\n")[0]}`,
      );
      const lines = text.trim().split("\n");
      lines.forEach((line, i) =>
        expect(
          !/^[✓✗].*:$/.test(line) || (lines[i + 1] ?? "").startsWith("0. "),
          `${place}: no story below ${line}`,
        ),
      );
      // The start and the steps can be the same for two of them.
      const own = (part: string) => part.split("\n").filter((line) => !/^(\d+\. .*)?$/.test(line));
      open = open.filter((part) => !own(part).some((line) => lines.includes(line)));
      count.printed++;
    } else if (block?.kind === "code" && block.title.endsWith(".log")) {
      model ||= shared;
      log = { name: block.title, body: block.body };
    } else if (block?.kind === "code" && block.title === "tests.json") {
      const [first] = tests(shared, "--cover", "steps");
      assert.deepEqual(JSON.parse(block.body), first, `${place}: the first test`);
      tried();
    } else if (block?.kind === "code") {
      expect(block.language === "qedo", `${place}: no test for a block of ${block.language}`);
      if (/^model "/m.test(block.body)) {
        [model, fragment] = [block.body, ""];
        if (main) shared = model;
      } else fragment = block.body;
      // Later examples can use it by its name.
      if (block.title) writeFileSync(join(folder, block.title), block.body);
      const { compiles, printed } = example();
      // A mistake that Qedo finds before it checks also needs a block that shows it.
      open = compiles
        ? complaints(printed)
        : printed.split("\n").filter((line) => line.startsWith("error:"));
      count.examples++;
      tried();
    }
  }
}
assert.equal(kinds.size, 2, `Only these tables were found: ${[...kinds]}`);
for (const event of events) verify(jar, "event.log", `${start}\n${event}\n`);
rmSync(folder, { recursive: true });

// The numbers and names can be others.
for (const words of promised)
  expect(outputs.includes(general(words)), `No example prints: ${words}`);
mistakes.forEach((model) => expect(shown.has(model), `No page shows this mistake:${model}`));

// The page about checking has each option of qedo check, and no other.
const usage = help.split("qedo models")[0] ?? "";
const options = (text: string) =>
  [...new Set([...text.matchAll(/--[a-z][a-z-]*/g)].map(([option]) => option))].sort();
const section = read("docs/checking.md").split("{#check-options}")[1]?.split("\n### ")[0] ?? "";
assert.deepEqual(options(section), options(usage), "The options of qedo check in checking.md");

/** The options that a page explains in the first cells of the tables of some sections. */
const explainedIn = (page: string, ids: string[]) =>
  options(
    ids
      .flatMap((id) => (page.split(`{#${id}}`)[1] ?? "").split(/\n###? /)[0]?.split("\n") ?? [])
      .map((line) => (line.startsWith("|") ? cells(line)[0] : ""))
      .join(),
  );
const usageOf = (command: string) =>
  options(help.split(`qedo ${command} `)[1]?.split("\n       qedo ")[0] ?? "");
const realCode = read("docs/real-code.md");
assert.deepEqual(
  explainedIn(realCode, ["verify-options"]),
  // Only for the drawing in Studio, so the row of --studio explains it.
  usageOf("verify").filter((option) => option !== "--impl"),
  "The options of qedo verify in real-code.md",
);
assert.deepEqual(
  explainedIn(realCode, ["cover", "tests-options"]),
  usageOf("tests"),
  "The options of qedo tests in real-code.md",
);

// Each row of the tables in the agent skill has a section that explains it.
for (const [file, sections] of Object.entries(elements)) {
  const skill = read(`../../${file}`);
  for (const [section, rows] of Object.entries(sections)) {
    const text = skill.split(`\n## ${section}\n`)[1]?.split("\n## ")[0] ?? "";
    const table = text.split("\n").filter((line) => line.startsWith("|"));
    assert.deepEqual(
      table.slice(2).map((line) => cells(line)[0]),
      Object.keys(rows),
      `The table "${section}" of ${file} differs from reference.ts`,
    );
    for (const [element, where] of Object.entries(rows))
      expect(explained.has(where), `${element} has no explanation with an example at ${where}`);
  }
}
/** The site needs to know each section, so that nothing new is missing there. */
const known = (file: string, section: string) =>
  expect(
    section in (elements[file] ?? {}) || lists.includes(section),
    `reference.ts does not have the section "${section}" of ${file}`,
  );
// So has each keyword and each function that the source knows.
const lexer = read("../../crates/qedo-core/src/lexer.rs");
const all = [...lexer.matchAll(/^ {4}\("(\w+)", TokenKind::/gm)].map((m) => m[1]);
assert.deepEqual(Object.keys(keywords), all, "The keywords in reference.ts and lexer.rs differ");
for (const [keyword, where] of Object.entries(keywords))
  expect(explained.has(where), `${keyword} has no explanation with an example at ${where}`);
const compiler = read("../../crates/qedo-checker/src/compile/expr.rs");
const functions = Object.keys(elements[language.from]?.["Built-ins"] ?? {}).join();
for (const [, name] of compiler.matchAll(/^ {4}\("(\w+)", Builtin::/gm))
  expect(functions.includes(`${name}(`), `The function ${name} is not in reference.ts`);

for (const [section, where] of Object.entries(language.replaced)) {
  expect(places.has(where.replace(/\.mdx?#/, "#")), `Links lead to ${where}, which is gone`);
  known(language.from, section);
}
// The build finds links to a missing section, but other sites may have them too.
for (const [file, { page }] of Object.entries(written))
  for (const [, section = ""] of read(`../../${file}`).matchAll(/^## (.*)$/gm)) {
    const id = section
      .toLowerCase()
      .replace(/[^\w\s-]/g, "")
      .replaceAll(" ", "-");
    expect(places.has(`${page}#${id}`), `${page}.md needs a section with {#${id}}`);
    known(file, section);
  }

assert.equal(problems.length, 0, "\n" + problems.join("\n\n"));
assert.ok(count.examples && count.printed && count.rows);
console.log(
  `Reference tests passed (${count.examples} examples, ${count.printed} results, ${count.rows} rows)`,
);
