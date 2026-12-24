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
import { examples, menu, pages } from "./pages.ts";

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

const listed = new Set(menu.flatMap(({ items }) => items));
for (const { to } of [...pages, ...examples])
  if (!listed.has(`generated/${to}`)) throw Error(`The menu does not have ${to}`);

const targets = new Map<string, string>(pages.map((page) => [page.from, page.to + ".md"]));
for (const page of examples)
  for (const model of page.models) targets.set(model.from, `${page.to}.md#${anchor(model.title)}`);

function link(from: string, href: string) {
  // The skill is also installed on its own, so it names the rest of the
  // repository by its address on GitHub.
  const source = github + "/blob/main/";
  const full = href.startsWith(source);
  if (!full && /^([a-z]+:|#)/.test(href)) return href;
  const [path = "", hash] = (full ? href.slice(source.length) : href).split("#");
  const file = normalize(full ? path : posix.join(posix.dirname(from), path)).replace(/\/$/, "");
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
for (const { from, to, label, title, omit } of pages) {
  let text = read(from).replace(/^---\n[\s\S]*?\n---\n/, "");
  if (title) text = text.replace(/^# .*$/m, "# " + title);
  if (omit) text = omitSections(from, text, omit);
  text = prose(text, (line) =>
    line
      .replace(/\]\(([^)\s]+)\)/g, (_, href: string) => `](${link(from, href)})`)
      // The agent skill names its other files in plain words: "see properties.md".
      .replace(/(?<![\w/([`.#-])[a-z-]+\.md\b/g, (name) => {
        const page = pages.find((p) => p.from === posix.join(posix.dirname(from), name));
        return page ? `[${page.label}](${page.to}.md)` : name;
      }),
  );
  writeFileSync(
    join(out, to + ".md"),
    front({
      slug: "/" + to,
      sidebar_label: label,
      custom_edit_url: `${github}/edit/main/${from}`,
    }) + text,
  );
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
