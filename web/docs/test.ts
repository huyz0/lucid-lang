// Checks the built site in a browser and its models with the qedo command.
// Run `npm run build` first. QEDO names the command, CHROME the browser.
import { spawnSync } from "node:child_process";
import { createServer } from "node:http";
import assert from "node:assert/strict";
import {
  existsSync,
  mkdtempSync,
  mkdirSync,
  readFileSync,
  readdirSync,
  statSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { extname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { chromium } from "playwright-core";
import { reference as referencePages } from "./reference.ts";
import { studioHash } from "./src/studio-link.ts";

const here = fileURLToPath(new URL(".", import.meta.url));
const site = join(here, "build");
const qedo = process.env.QEDO ?? "qedo";

// Every model with an "Open in Studio" link must be one that Studio can check.
const folder = mkdtempSync(join(tmpdir(), "qedo-docs-"));
let models = 0;
for (const file of readdirSync(join(here, "docs"), { recursive: true, encoding: "utf8" })) {
  if (!/\.mdx?$/.test(file)) continue;
  const text = readFileSync(join(here, "docs", file), "utf8");
  for (const [, source = ""] of text.matchAll(/^```qedo[^\n]*\n([\s\S]*?)^```$/gm)) {
    if (!studioHash(source)) continue;
    const model = join(folder, `${models++}.qed`);
    writeFileSync(model, source);
    const { status, stdout, stderr, error } = spawnSync(qedo, ["check", model], {
      encoding: "utf8",
    });
    if (error) throw error;
    assert.ok(
      status === 0 || status === 1,
      `${file}: exit ${status}\n${stdout}${stderr}\n${source}`,
    );
  }
}

// What the pages say that Qedo prints must be what it prints: for the last whole
// model above it, together with the last fragment since then, if any.
const z3 = !spawnSync("z3", ["--version"]).error;
if (!z3) console.warn("Z3 is not installed, so the proofs on the pages were not tried.");
let outputs = 0;
for (const file of readdirSync(join(here, "docs"), { recursive: true, encoding: "utf8" })) {
  if (!/\.mdx?$/.test(file) || file.startsWith("generated")) continue;
  // test-reference.ts tests these, with a fresh start at each heading.
  if (referencePages.includes(file.replaceAll("\\", "/"))) continue;
  const text = readFileSync(join(here, "docs", file), "utf8");
  let model = "",
    fragment = "";
  const run = (command: string) => {
    const path = join(folder, `output${outputs++}.qed`);
    writeFileSync(path, `${model}\n${fragment}`);
    return spawnSync(qedo, [command, path], { encoding: "utf8" }).stdout;
  };
  for (const [, language, body = ""] of text.matchAll(/^```(qedo|text)[^\n]*\n([\s\S]*?)^```$/gm)) {
    if (language === "qedo") {
      if (studioHash(body)) [model, fragment] = [body, ""];
      else fragment = body;
    } else if (model && z3 && /, for every /.test(body)) {
      // Which example Z3 finds depends on its version, so compare the verdicts.
      const verdicts = (lines: string): string[] =>
        lines.match(/^(PROVED|NOT PROVED|BROKEN) .*/gm) ?? [];
      const printed = verdicts(run("induct"));
      assert.ok(verdicts(body).length);
      for (const line of verdicts(body)) assert.ok(printed.includes(line), `${file}: ${line}`);
    } else if (model && /^[✓✗] /.test(body)) {
      const stdout = run("check");
      const plain = (lines: string) => lines.replace(/^ +/gm, "").trim();
      const shown = `${file}:\n${body}\nQedo prints:\n${stdout}`;
      assert.ok(plain(stdout).includes(plain(body)), shown);
      // The page must not stop before the lines that explain a run.
      const [, rest = ""] = plain(stdout).split(plain(body));
      assert.doesNotMatch(rest, /^\n.* could happen while this repeats/, shown);
    }
  }
}
assert.ok(outputs >= 20, `Only ${outputs} printed results found`);

// The code on these pages is that of the examples, whose test.sh runs it.
const jar = join(here, "../../examples/cookie-jar");
const cases = ["practical-cases", "database-cases"].map((name) =>
  join(here, "../../examples", name),
);
const sources = [jar, ...cases].flatMap((folder) =>
  readdirSync(folder, { recursive: true, encoding: "utf8" })
    .filter((file) => !file.includes("node_modules"))
    .map((file) => join(folder, file)),
);
let files = 0;
for (const page of [
  "connect/bind",
  "connect/generate-tests",
  "connect/logs",
  "workflows/find-a-race",
  "cases/charge-twice",
  "cases/old-price",
  "cases/old-answer",
  "cases/same-page",
  "cases/missed-message",
  "cases/nobody-left",
  "cases/last-seat",
  "cases/cancel-first",
  "cases/one-in-charge",
  "cases/just-saved",
  "cases/restart",
  "cases/no-connections",
  "cases/missed-row",
  "generated/go",
  "generated/jvm",
  "generated/rust",
  "generated/typescript",
]) {
  const file = join(here, `docs/${page}.${page.startsWith("generated/") ? "md" : "mdx"}`);
  const text = readFileSync(file, "utf8");
  for (const [, title = "", body] of text.matchAll(/^```\w+ title="([^"]+)"\n([\s\S]*?)^```$/gm)) {
    // Models that the case itself is about are only on the page.
    if (
      /^(robot|price-tag|typing|party|chat|team|seat|pizza|report|photo|restart|shop|orders)\.qed$/.test(
        title,
      )
    )
      continue;
    const same = sources.some(
      (file) =>
        file.replaceAll("\\", "/").endsWith(`/${title}`) &&
        readFileSync(file, "utf8").replaceAll("\r\n", "\n") === body,
    );
    assert.ok(same, `${page}: ${title} differs from the code in examples`);
    files++;
  }
}
assert.equal(files, 98);

// The answers of qedo verify to the diaries on the page about logs.
const logs = readFileSync(join(here, "docs/connect/logs.mdx"), "utf8");
const diaries = [...logs.matchAll(/^```json\n([\s\S]*?)^```$/gm)].map((m) => m[1] ?? "");
const answers = [...logs.matchAll(/^```text\n([\s\S]*?)^```$/gm)].map((m) => m[1]);
assert.equal(diaries.length, 2);
assert.deepEqual(
  diaries.map((diary) => {
    writeFileSync(join(folder, "party.log"), diary);
    const args = ["verify", join(jar, "go/cookie-jar.qed"), "party.log"];
    return spawnSync(qedo, args, { cwd: folder, encoding: "utf8" }).stdout;
  }),
  answers,
);

// The three ways to bind on the page about bindings give the same adapter.
const bindings = readFileSync(join(here, "docs/generated/bindings.md"), "utf8");
const three = bindings.slice(bindings.indexOf("## Three ways"), bindings.indexOf("## Finding"));
const blocks = [...three.matchAll(/^```\w+\n([\s\S]*?)^```$/gm)].map((m) => m[1] ?? "");
assert.equal(blocks.length, 4);
const [code = "", annotated = "", comments = "", mapping = ""] = blocks;
writeFileSync(join(folder, "shelf.go"), code);
writeFileSync(join(folder, "jar.qed"), annotated);
writeFileSync(join(folder, "plain.qed"), annotated.replace(/^ *@.*\n/gm, ""));
writeFileSync(join(folder, "commented.go"), comments + code);
writeFileSync(join(folder, "jar.attach.yaml"), mapping);
const adapters = [
  ["jar.qed"],
  ["plain.qed", "commented.go"],
  ["plain.qed", "--attach", "jar.attach.yaml"],
].map((args) => {
  const { status, stdout, stderr } = spawnSync(qedo, ["bind", ...args], {
    cwd: folder,
    encoding: "utf8",
  });
  assert.equal(status, 0, stderr);
  return stdout;
});
assert.ok(adapters[0]?.includes("ShelfBinding"));
assert.equal(new Set(adapters).size, 1);

// Each annotation on its page connects the model with the Go code there.
const notes = readFileSync(join(here, "docs/generated/native-annotations.md"), "utf8");
const syntax = notes.slice(notes.indexOf("## Syntax"), notes.indexOf("## Finding local"));
const kitchen = /^```go\n([\s\S]*?)^```$/m.exec(syntax)?.[1] ?? "";
const annotatedModels = [...syntax.matchAll(/^```qedo\n([\s\S]*?)^```$/gm)].map((m) => m[1] ?? "");
const places = [...syntax.matchAll(/^\| `(@location\((?!url).*?\))` \|/gm)].map((m) => m[1] ?? "");
const [module = ""] = annotatedModels.splice(3, 1);
assert.ok(module.startsWith('model "Kids"'), module);
writeFileSync(join(folder, "kids.qed"), module);
assert.ok(annotatedModels.length === 9 && places.length === 4, "The page about annotations");
mkdirSync(join(folder, "src"));
writeFileSync(join(folder, "src/kitchen.go"), kitchen);
const [simple = ""] = annotatedModels;
const elsewhere = places.map((place) => simple.replace('@location("src")', place));
const inOne = simple
  .replace('@location("src")', '@location("src")\n@bind("kitchen.Shelf")')
  .replace("var cookies", '@field("inside")\nvar cookies')
  .replace("    action", '    @bind("kitchen.go", "Shelf.Grab")\n    action');
for (const model of [...annotatedModels, ...elsewhere, inOne]) {
  const service = model.includes("url=");
  writeFileSync(join(folder, "annotated.qed"), model);
  const args = [service ? "check" : "bind", "annotated.qed"];
  const { status, stdout, stderr } = spawnSync(qedo, args, { cwd: folder, encoding: "utf8" });
  // The transfers of the service come to an end, which `check` calls a deadlock.
  assert.ok(status === 0 || (service && status === 1), `${model}\n${stderr}`);
  assert.ok(service || /a\.target\.(Take|Grab)\(s\.IntID\(\)\)/.test(stdout), stdout);
}

// The page about the mapping file: what `qedo attach` writes, and what it can say.
const attached = readFileSync(join(here, "docs/generated/attached-models.md"), "utf8");
const parts = [...attached.matchAll(/^```(?:go|yaml|qedo)\n([\s\S]*?)^```$/gm)].map(
  (m) => m[1] ?? "",
);
assert.equal(parts.length, 5);
const [goJar = "", plainJar = "", written = "", shelf = "", header = ""] = parts;
const run = (...args: string[]) => {
  const { status, stdout, stderr } = spawnSync(qedo, args, { cwd: folder, encoding: "utf8" });
  assert.equal(status, 0, stderr);
  return stdout;
};
assert.ok(kitchen.startsWith(goJar), "Both pages have the same jar");
writeFileSync(join(folder, "attached.qed"), plainJar);
assert.equal(run("attach", "attached.qed", "--to", "src/kitchen.go"), written);
const lines = run("attach", "attached.qed", "--to", "src/kitchen.go", "--inline");
assert.equal(header, `${lines.trimEnd()}\n\n${plainJar}`);
writeFileSync(join(folder, "header.qed"), header);
writeFileSync(join(folder, "attached.yaml"), written);
const adapter = run("bind", "header.qed");
assert.equal(adapter, run("bind", "attached.qed", "--attach", "attached.yaml"));
assert.ok(adapter.includes("a.target.Take(s.IntID())"));
const counted = plainJar
  .replace("actor", "var eaten: 0..3 = 0\n\nactor")
  .replace("cookies -= 1", "cookies -= 1\n        eaten += 1");
writeFileSync(join(folder, "counted.qed"), counted);
writeFileSync(join(folder, "shelf.yaml"), shelf);
assert.ok(run("bind", "counted.qed", "--attach", "shelf.yaml").includes("a.target.inside"));

// Links to sections of the language reference still find them on its first page.
const reference = readFileSync(join(here, "../../skills/qedo/references/language.md"), "utf8");
const first = readFileSync(join(here, "docs/language.md"), "utf8");
for (const [, name = ""] of reference.matchAll(/^## (.*)$/gm)) {
  const anchor = name
    .toLowerCase()
    .replace(/[^\w\s-]/g, "")
    .replaceAll(" ", "-");
  assert.ok(first.includes(` {#${anchor}}\n`), `language.md has no anchor ${anchor}`);
}

// The command line page names every command.
const usage = spawnSync(qedo, ["--help"], { encoding: "utf8" }).stderr;
const commands = new Set([...usage.matchAll(/^(?:usage:| {6}) qedo ([a-z]+)/gm)].map((m) => m[1]));
assert.ok(commands.has("check") && commands.has("mcp"), usage);
const page = readFileSync(join(here, "docs/command-line.md"), "utf8");
for (const name of commands) assert.ok(page.includes(`\`qedo ${name}`), `No qedo ${name}`);
assert.ok(models > 20, `Only ${models} models found`);
assert.equal(studioHash('refines "bank.qed" where a means b'), null);
assert.equal(studioHash('model "M"\nrefines "bank.qed" where a means b'), null);
assert.equal(studioHash('model "M"\nuse "bank.qed" as Bank'), null);
assert.ok(studioHash('model "M"\nrefines "patterns/lock" where:'));

const types: Record<string, string> = {
  ".html": "text/html",
  ".js": "text/javascript",
  ".css": "text/css",
  ".svg": "image/svg+xml",
  ".json": "application/json",
  ".woff2": "font/woff2",
};
const server = createServer((request, response) => {
  const path = decodeURIComponent(new URL(request.url ?? "/", "http://x").pathname);
  let file = join(site, path.replace(/^\/qedo\//, "/"));
  if (existsSync(file) && statSync(file).isDirectory()) file = join(file, "index.html");
  if (!path.startsWith("/qedo/") || !existsSync(file)) return void response.writeHead(404).end();
  response.writeHead(200, { "Content-Type": types[extname(file)] ?? "application/octet-stream" });
  response.end(readFileSync(file));
});
await new Promise<void>((done) => server.listen(0, "127.0.0.1", done));
const address = server.address();
assert.ok(address && typeof address === "object");
const home = `http://127.0.0.1:${address.port}/qedo/`;

const browser = await chromium.launch(
  process.env.CHROME ? { executablePath: process.env.CHROME } : { channel: "chrome" },
);
try {
  for (const colorScheme of ["light", "dark"] as const) {
    const context = await browser.newContext({
      colorScheme,
      viewport: { width: 390, height: 844 },
    });
    const page = await context.newPage();
    page.setDefaultTimeout(8000);
    const problems: string[] = [];
    page.on("pageerror", (error) => problems.push(String(error)));
    page.on("response", (r) => r.status() >= 400 && problems.push(`${r.status()} ${r.url()}`));
    for (const path of [
      "",
      "docs/getting-started/",
      "docs/learn/first-file/",
      "docs/learn/shape/",
      "docs/learn/remembering/",
      "docs/learn/making-things-happen/",
      "docs/learn/what-must-be-true/",
      "docs/learn/many-at-once/",
      "docs/learn/talking-to-each-other/",
      "docs/learn/check-and-prove/",
      "docs/command-line/",
      "docs/connect/how/",
      "docs/connect/bind/",
      "docs/connect/generate-tests/",
      "docs/connect/logs/",
      "docs/connect/prove/",
      "docs/workflows/find-a-race/",
      "docs/workflows/design-first/",
      "docs/workflows/start-from-code/",
      "docs/workflows/ci/",
      "docs/cases/",
      "docs/cases/old-answer/",
      "docs/cases/same-page/",
      "docs/cases/missed-message/",
      "docs/cases/stuck/",
      "docs/cases/no-connections/",
      "docs/cases/nobody-left/",
      "docs/cases/missed-row/",
      "docs/cases/just-saved/",
      "docs/cases/charge-twice/",
      "docs/cases/old-price/",
      "docs/cases/lost-job/",
      "docs/cases/last-seat/",
      "docs/cases/cancel-first/",
      "docs/cases/one-in-charge/",
      "docs/cases/restart/",
      "docs/cases/new-column/",
      "docs/examples/",
      "docs/ai/",
      "docs/comparison/",
      "docs/language/",
      "docs/language/types/",
      "docs/language/variables/",
      "docs/language/expressions/",
      "docs/language/functions/",
      "docs/language/actions/",
      "docs/language/actors/",
      "docs/language/modules/",
      "docs/language/tour/",
      "docs/properties/",
      "docs/events/",
      "docs/messaging/",
      "docs/checking/",
      "docs/views/",
      "docs/real-code/",
      "docs/glossary/",
      "docs/studio-guide/",
      "docs/local-studio/",
      "docs/bindings/",
      "docs/implementation-bindings/",
    ]) {
      await page.goto(home + path, { waitUntil: "networkidle" });
      const found = await page.evaluate(() => {
        const wide = document.documentElement.scrollWidth - innerWidth;
        // Green, if any, shows as a colour whose green part clearly leads.
        const green = new Set<string>();
        for (const el of document.querySelectorAll("body *")) {
          const style = getComputedStyle(el);
          for (const colour of [
            style.color,
            style.backgroundColor,
            style.borderTopColor,
            style.fill,
          ]) {
            const [r = 0, g = 0, b = 0, a = 1] = (colour.match(/[\d.]+/g) ?? []).map(Number);
            if (a && g > r + 12 && g > b + 12) green.add(`${el.className}: ${colour}`);
          }
        }
        // Text needs a contrast of 4.5 with what is behind it.
        const parse = (colour: string) => (colour.match(/[\d.]+/g) ?? []).map(Number);
        const light = (colour: number[]) => {
          const [r = 0, g = 0, b = 0] = colour
            .slice(0, 3)
            .map((v) =>
              v / 255 <= 0.04045 ? v / 255 / 12.92 : ((v / 255 + 0.055) / 1.055) ** 2.4,
            );
          return 0.2126 * r + 0.7152 * g + 0.0722 * b;
        };
        const faint = new Set<string>();
        for (const el of document.querySelectorAll<HTMLElement>("#__docusaurus *")) {
          const text = [...el.childNodes].some((n) => n.nodeType === 3 && n.textContent?.trim());
          if (!text || !el.checkVisibility()) continue;
          let back: Element | null = el;
          while (back && (parse(getComputedStyle(back).backgroundColor)[3] ?? 1) < 0.5)
            back = back.parentElement;
          if (!back) continue;
          const pair = [el, back].map((e, i) => {
            const style = getComputedStyle(e);
            return light(parse(i ? style.backgroundColor : style.color));
          });
          const ratio = (Math.max(...pair) + 0.05) / (Math.min(...pair) + 0.05);
          if (ratio < 4.5) faint.add(`${el.className || el.tagName}: ${ratio.toFixed(1)}`);
        }
        return {
          faint: [...faint],
          wide,
          green: [...green],
          grey: getComputedStyle(document.body.parentElement!).backgroundColor,
        };
      });
      assert.ok(found.wide <= 0, `${path} scrolls sideways by ${found.wide}px`);
      assert.deepEqual(found.faint, [], `${path} has faint text in ${colorScheme}`);
      assert.deepEqual(found.green, [], `${path} uses green`);
      assert.equal(found.grey, colorScheme === "dark" ? "rgb(25, 25, 25)" : "rgb(255, 255, 255)");
    }
    assert.deepEqual(problems, []);
    await context.close();
  }

  const page = await browser.newPage({ viewport: { width: 1280, height: 800 } });
  page.setDefaultTimeout(8000);
  await page.goto(home + "docs/getting-started/");
  await page.locator(".navbar__search-input").click();
  await page.keyboard.type("lossy channel");
  await page.locator('[class*="suggestion"]').first().waitFor();

  if (existsSync(join(site, "studio/index.html"))) {
    const [studio] = await Promise.all([
      page.waitForEvent("popup"),
      page.locator(".openStudio").first().click(),
    ]);
    studio.setDefaultTimeout(8000);
    await studio.locator("#filename").getByText("last-cookie.qed", { exact: true }).waitFor();
    await studio.locator("#badge").getByText("Failed").waitFor();
    await studio.close();
    await page.locator('.navbar a[href$="/studio/"]').click();
    await page.waitForSelector("#editor .cm-content");
  } else console.warn("Studio is not in the build, so its links were not tried.");
  console.log(`Documentation tests passed (${models} models)`);
} finally {
  await browser.close();
  server.close();
}
