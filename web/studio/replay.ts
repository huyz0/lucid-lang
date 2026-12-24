import { atIndex, required } from "./guards.ts";
import type * as T from "./types.ts";
import * as v from "valibot";
import { parse } from "./machine.ts";
const text = v.string(),
  number = v.number(),
  branch = v.union([text, number]);
const part = v.object({ path: text, source: text });
const site = v.object({
  line: number,
  column: number,
  endLine: number,
  endColumn: number,
  role: text,
  file: v.exactOptional(number),
  field: v.exactOptional(v.nullable(number)),
  branch: v.exactOptional(v.nullable(branch)),
});
const step = v.object({
  action: text,
  text,
  roles: v.array(text),
  branch: v.exactOptional(v.nullable(branch)),
  expected: v.exactOptional(v.boolean()),
  failed: v.exactOptional(v.boolean()),
  values: v.record(text, v.union([text, v.boolean(), number])),
});
const runSchema = v.object({
  status: text,
  message: text,
  steps: v.pipe(v.array(step), v.nonEmpty()),
});
type Run = v.InferOutput<typeof runSchema>;
const reportSchema = v.object({
  ...part.entries,
  format: v.literal("qedo-studio/1"),
  model: text,
  implementation: v.nullish(text),
  parts: v.nullish(v.array(part)),
  actions: v.record(text, v.array(site)),
  runs: v.pipe(v.array(runSchema), v.nonEmpty()),
});
type ReplayReport = ReturnType<typeof readReplay>;

// Imported evidence is data only. Keep coordinates tied to its exact snapshot.
export function readReplay(text: string) {
  const data: unknown = JSON.parse(text);
  if (!v.is(reportSchema, data)) throw Error("Expected qedo-studio/1");
  const files = [data, ...(data.parts ?? [])].map(({ path, source }) => ({
    path,
    lines: source.split(/\r?\n/),
  }));
  for (const sites of Object.values(data.actions)) {
    for (const { line, column, endLine, endColumn, file = 0 } of sites) {
      const source = files[file];
      if (!Number.isInteger(file) || !source) throw Error("Invalid file index");
      const first = source.lines[line - 1],
        last = source.lines[endLine - 1];
      if (
        first === undefined ||
        last === undefined ||
        line > endLine ||
        ![column, endColumn].every((n) => Number.isInteger(n) && n > 0) ||
        column > Array.from(first).length + 1 ||
        endColumn > Array.from(last).length + 1 ||
        (line === endLine && column >= endColumn)
      )
        throw Error("Invalid source span");
    }
  }
  for (const run of data.runs)
    for (const s of run.steps)
      if (!Object.hasOwn(data.actions, s.action))
        throw Error("Invalid replay step");
  return { ...data, model: data.model.replaceAll("\r\n", "\n"), files };
}

/** Whether the code failed its proof, or its log the model. */
export function failedRun(run: Run) {
  return ["COUNTEREXAMPLE", "DEVIATES", "BREAKS", "INCOMPLETE"].includes(
    run.status,
  );
}

export function replayTrace(run: Run) {
  return {
    failure: run.status + " · " + run.message,
    steps: run.steps.map((s, i) => ({
      action: s.action,
      roles: s.roles,
      ...(s.branch != null ? { branch: s.branch } : {}),
      text: s.text,
      expected:
        i > 0 && atIndex(run.steps, i - 1).expected === true
          ? atIndex(run.steps, i - 1).values
          : null,
      failed:
        s.failed ??
        (run.status === "COUNTEREXAMPLE" && i === run.steps.length - 1),
      state: {
        globals: Object.fromEntries(
          Object.entries(s.values).map(([key, v]) => [key, { v }]),
        ),
        actors: [],
        channels: [],
      },
    })),
  };
}

// Follow actor-qualified names, including repeated action names on different actors.
export function followAction(
  editor: T.StudioEditor,
  key: string,
  role: string | undefined,
  ordinal = 0,
) {
  const doc = editor.state.doc,
    { clean, heads } = parse(doc.toString());
  let actor = "",
    active = false,
    target;
  for (const i of heads.keys()) {
    const line = atIndex(clean, i);
    if (!line.trim()) continue;
    if (role === "var" || role === "invariant") {
      const matches =
        role === "var"
          ? /^var\s/.test(line)
          : /^expect\s.*:\s*always\b/.test(line);
      if (matches && ordinal-- === 0) {
        target = i;
        break;
      }
      continue;
    }
    if (/^\S/.test(line)) actor = line.match(/^actor\s+(\w+)/)?.[1] ?? "";
    const name = line.trim().match(/^action\s+(\w+)/)?.[1];
    if (name) {
      active = (actor ? actor + "." : "") + name === key;
      if (active) target = i;
    } else if (active) {
      if (!/^\s/.test(line)) break;
      if (
        ["guard", "enabled"].includes(role ?? "") &&
        /^\s+when\b/.test(line)
      ) {
        target = i;
        break;
      }
      if (
        ["write", "helper", "call", "ensures", "commit"].includes(role ?? "") &&
        /^\s+let\b/.test(line) &&
        ordinal-- === 0
      ) {
        target = i;
        break;
      }
    }
  }
  if (target !== undefined) {
    const line = doc.line(target + 1);
    editor.highlight(
      { from: line.from + line.text.search(/\S/), to: line.to },
      true,
    );
  } else editor.highlight(null);
}

export function showSource(
  panel: HTMLElement,
  report: ReplayReport | null,
  key: string | undefined,
  frame: T.Trace["steps"][number] | undefined,
  editor: T.StudioEditor,
) {
  panel.replaceChildren();
  const sites =
    report && key && Object.hasOwn(report.actions, key)
      ? (report.actions[key] ?? [])
      : [];
  panel.hidden = !sites.length || !frame;
  if (panel.hidden || !report || !frame || !key) return;
  const title = document.createElement("strong");

  const links = document.createElement("div"),
    snippet = document.createElement("pre");
  panel.append(title, links, snippet);
  const roles = frame.roles ?? ["action", "commit", "enabled", "ensures"];
  const ordered = [...new Set([...roles, ...sites.map((s) => s.role)])].flatMap(
    (role) => {
      const matches = sites.filter(
        (s) =>
          s.role === role &&
          (!s.branch || !frame.branch || s.branch === frame.branch),
      );
      // An observed run has a concrete teller. Keep its state fields in
      // model order even when the implementation writes in reverse.
      return frame.branch
        ? matches.sort((a, b) => (a.field ?? 0) - (b.field ?? 0))
        : matches;
    },
  );
  const buttons = ordered.map((site) => {
    const button = document.createElement("button");
    button.textContent = site.role + " " + site.line;
    button.dataset.role = site.role;
    button.onclick = () => {
      buttons.forEach((b) => {
        b.setAttribute("aria-pressed", String(b === button));
      });
      snippet.replaceChildren();
      const { path, lines } = atIndex(report.files, site.file ?? 0);
      title.textContent = [
        path.split(/[\\/]/).at(-1),
        report.implementation,
        key,
      ]
        .filter(Boolean)
        .join(" · ");
      title.title = path;
      const { line, column, endLine, endColumn } = site;
      for (
        let n = Math.max(1, line - 2);
        n <= Math.min(lines.length, endLine + 2);
        n++
      ) {
        const row = document.createElement("span"),
          num = document.createElement("i");
        num.textContent = String(n);
        row.append(num);
        const chars = Array.from(atIndex(lines, n - 1));
        if (n >= line && n <= endLine) {
          const a = n === line ? column - 1 : 0,
            b = n === endLine ? endColumn - 1 : chars.length;
          const mark = document.createElement("mark");
          mark.textContent = chars.slice(a, b).join("");
          mark.classList.toggle(
            "fault",
            Boolean(frame.failed) && roles.includes(site.role),
          );
          row.append(chars.slice(0, a).join(""), mark, chars.slice(b).join(""));
        } else row.append(chars.join(""));
        snippet.append(row);
      }
      snippet.scrollTop = Math.max(
        0,
        required(snippet.querySelector("mark"), "mark").offsetTop -
          snippet.clientHeight / 3,
      );
      snippet.scrollLeft = Math.max(
        0,
        required(snippet.querySelector("mark"), "mark").offsetLeft - 90,
      );
      const ordinal = sites.filter(
        (s) => s.role === site.role && s.line < line,
      ).length;
      followAction(
        editor,
        key,
        site.role,
        site.field != null && Number.isInteger(site.field)
          ? site.field
          : ordinal,
      );
    };
    links.append(button);
    return button;
  });
  buttons[0]?.click();
}
