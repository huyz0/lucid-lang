// Copies the Markdown and models listed in pages.ts into docs/generated, with
// links that work on the site, and Studio's build into static/studio.
import {
  cpSync,
  existsSync,
  mkdirSync,
  readFileSync,
  rmSync,
  statSync,
  writeFileSync,
} from "node:fs";
import { dirname, join, normalize, posix } from "node:path";
import { fileURLToPath } from "node:url";
import { examples, language, menu, pages, written } from "./pages.ts";

const here = dirname(fileURLToPath(import.meta.url));
const repo = join(here, "../..");
const out = join(here, "docs/generated");
const github = "https://github.com/huyz0/qedo";
const read = (path: string) => readFileSync(join(repo, path), "utf8").replaceAll("\r\n", "\n");

/** GitHub's anchor for a heading. Docusaurus makes the same one. */
const anchor = (title: string) =>
  title
    .toLowerCase()
    .replace(/[^\p{L}\p{N}\s_-]/gu, "")
    .trim()
    .replace(/\s/g, "-");

const listed = new Set(
  menu
    .flatMap(({ items }) => items)
    .flatMap((item) => (typeof item === "string" ? item : item.items)),
);
for (const { to } of [...pages.filter((page) => !page.hidden), ...examples, ...language.parts])
  if (!listed.has(`generated/${to}`)) throw Error(`The menu does not have ${to}`);

const targets = new Map<string, string>(pages.map((page) => [page.from, page.to + ".md"]));
for (const [from, { page }] of Object.entries(written)) targets.set(from, `../${page}.md`);
for (const page of examples)
  for (const model of page.models) targets.set(model.from, `${page.to}.md#${anchor(model.title)}`);

/** The page and anchor of each section of the language reference. */
const sections = new Map([
  [anchor(language.introduced), `../language.md#${anchor(language.introduced)}`],
]);
for (const [name, page] of Object.entries(language.replaced))
  sections.set(anchor(name), `../${page}`);
for (const { to, sections: names } of language.parts)
  for (const name of names) sections.set(anchor(name), `${to}.md#${anchor(name)}`);

/** Every link becomes one from docs/generated; `up` leads there from the page. */
function link(from: string, href: string, up = "") {
  const target = resolve(from, href);
  return /^([a-z]+:|#)/.test(target) ? target : up + target;
}

function resolve(from: string, href: string) {
  if (from === language.from && href.startsWith("#")) href = posix.basename(from) + href;
  // The skill is also installed on its own, so it names the rest of the
  // repository by its address on GitHub.
  const source = github + "/blob/main/";
  const full = href.startsWith(source);
  if (!full && /^([a-z]+:|#)/.test(href)) return href;
  const [path = "", hash] = (full ? href.slice(source.length) : href).split("#");
  const file = normalize(full ? path : posix.join(posix.dirname(from), path)).replace(/\/$/, "");
  if (file === language.from) {
    if (!hash) return "../language.md";
    const section = sections.get(hash);
    if (!section) throw Error(`${from}: no such section ${href}`);
    return section;
  }
  const target = targets.get(file);
  if (target) return target + (hash && !target.includes("#") ? "#" + hash : "");
  if (!existsSync(join(repo, file))) throw Error(`${from}: no such file ${href}`);
  const kind = statSync(join(repo, file)).isDirectory() ? "tree" : "blob";
  return `${github}/${kind}/main/${file}${hash ? "#" + hash : ""}`;
}

/** Applies `change` outside fenced code. */
function prose(text: string, change: (line: string) => string) {
  let fence = false;
  return text
    .split("\n")
    .map((line) => {
      if (/^\s*```/.test(line)) {
        fence = !fence;
        return line;
      }
      return fence ? line : change(line);
    })
    .join("\n");
}

function omitSections(from: string, text: string, names: string[]) {
  const left = new Set(names);
  let skip = false,
    fence = false;
  const kept = text.split("\n").filter((line) => {
    if (/^\s*```/.test(line)) fence = !fence;
    else if (!fence && /^##? /.test(line)) {
      const name = line.replace(/^#+ /, "");
      skip = names.includes(name);
      left.delete(name);
    }
    return !skip;
  });
  if (left.size) throw Error(`${from}: no section ${[...left].join(", ")}`);
  return kept.join("\n");
}

const front = (fields: Record<string, string>) =>
  "---\n" +
  Object.entries(fields)
    .map(([k, v]) => `${k}: ${JSON.stringify(v)}\n`)
    .join("") +
  "---\n\n";

rmSync(out, { recursive: true, force: true });
mkdirSync(out, { recursive: true });
const write = (from: string, to: string, label: string, markdown: string) => {
  const up = "../".repeat(to.split("/").length - 1);
  const text = prose(markdown, (line) =>
    line
      .replace(/\]\(([^)\s]+)\)/g, (_, href: string) => `](${link(from, href, up)})`)
      // The agent skill names its other files in plain words: "see properties.md".
      .replace(/(?<![\w/([`.#-])[a-z-]+\.md\b/g, (name) => {
        const path = posix.join(posix.dirname(from), name);
        const label = written[path]?.label ?? pages.find((page) => page.from === path)?.label;
        return label ? `[${label}](${up}${targets.get(path)})` : name;
      }),
  );
  mkdirSync(dirname(join(out, to)), { recursive: true });
  writeFileSync(
    join(out, to + ".md"),
    front({
      slug: "/" + to,
      sidebar_label: label,
      displayed_sidebar: "docs",
      custom_edit_url: `${github}/edit/main/${from}`,
    }) + text,
  );
};
for (const { from, to, label, title, omit } of pages) {
  let text = read(from).replace(/^---\n[\s\S]*?\n---\n/, "");
  if (title) text = text.replace(/^# .*$/m, "# " + title);
  if (omit) text = omitSections(from, text, omit);
  write(from, to, label, text);
}

const all = [...prose(read(language.from), (line) => line.replace(/^## /, "\0")).split("\0")]
  .slice(1)
  .map((text) => [text.slice(0, text.indexOf("\n")), text] as const);
const used = [
  language.introduced,
  ...Object.keys(language.replaced),
  ...language.parts.flatMap((part) => part.sections),
];
if (
  all
    .map(([name]) => name)
    .sort()
    .join() !== used.sort().join()
)
  throw Error(`${language.from}: each section must be on one page in pages.ts`);
for (const { to, label, sections: names } of language.parts) {
  const texts = names.map((name) => "## " + all.find(([title]) => title === name)?.[1].trim());
  write(language.from, to, label, `# ${label}\n\n${texts.join("\n\n")}\n`);
}
for (const page of examples) {
  const models = page.models.map(
    ({ from, title, about }) =>
      `## ${title}\n\n${about}\n\n\`\`\`qedo title="${posix.basename(from)}"\n${read(from).trimEnd()}\n\`\`\`\n`,
  );
  writeFileSync(
    join(out, page.to + ".md"),
    front({
      slug: "/" + page.to,
      sidebar_label: page.title,
      custom_edit_url: `${github}/tree/main/examples`,
    }) + `# ${page.title}\n\n${page.intro}\n\n${models.join("\n")}`,
  );
}

const studio = join(repo, "web/studio/dist/index.html");
rmSync(join(here, "static/studio"), { recursive: true, force: true });
if (existsSync(studio)) cpSync(studio, join(here, "static/studio/index.html"));
else if (process.env.REQUIRE_STUDIO) throw Error("Build Studio first: see web/studio/README.md");
else console.warn("Studio is not built, so its links will not work. See web/studio/README.md.");
