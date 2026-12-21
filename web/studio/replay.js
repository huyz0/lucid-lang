import { parse } from "./machine.js";

// Imported evidence is data only. Keep coordinates tied to its exact snapshot.
export function readReplay(text) {
  const r = JSON.parse(text);
  if (
    r?.format !== "lucid-studio/1" ||
    typeof r.source !== "string" ||
    typeof r.model !== "string" ||
    typeof r.path !== "string" ||
    (r.implementation != null && typeof r.implementation !== "string") ||
    !Array.isArray(r.runs) ||
    !r.runs.length ||
    !r.actions
  )
    throw Error("Expected lucid-studio/1");
  r.model = r.model.replaceAll("\r\n", "\n");
  if (!Array.isArray(r.parts ?? [])) throw Error("Invalid parts");
  r.files = [r, ...(r.parts ?? [])].map(({ path, source }) => {
    if (typeof path !== "string" || typeof source !== "string")
      throw Error("Invalid file");
    return { path, lines: source.split(/\r?\n/) };
  });
  for (const sites of Object.values(r.actions)) {
    if (!Array.isArray(sites)) throw Error("Invalid action");
    for (const { line, column, endLine, endColumn, role, file = 0 } of sites) {
      if (!Number.isInteger(file) || !r.files[file])
        throw Error("Invalid file index");
      const { lines } = r.files[file];
      if (
        ![line, column, endLine, endColumn].every(
          (n) => Number.isInteger(n) && n > 0,
        ) ||
        line > endLine ||
        endLine > lines.length ||
        column > Array.from(lines[line - 1]).length + 1 ||
        endColumn > Array.from(lines[endLine - 1]).length + 1 ||
        (line === endLine && column >= endColumn) ||
        typeof role !== "string"
      )
        throw Error("Invalid source span");
    }
  }
  for (const run of r.runs) {
    if (
      !Array.isArray(run.steps) ||
      !run.steps.length ||
      typeof run.status !== "string" ||
      typeof run.message !== "string"
    )
      throw Error("Invalid run");
    for (const s of run.steps)
      if (
        typeof s.action !== "string" ||
        !Object.hasOwn(r.actions, s.action) ||
        typeof s.text !== "string" ||
        !Array.isArray(s.roles) ||
        !s.roles.every((v) => typeof v === "string") ||
        !s.values ||
        typeof s.values !== "object" ||
        !Object.values(s.values).every((v) =>
          ["number", "string", "boolean"].includes(typeof v),
        )
      )
        throw Error("Invalid replay step");
  }
  return r;
}

export function replayTrace(run) {
  return {
    failure: run.status + " · " + run.message,
    steps: run.steps.map((s, i) => ({
      action: s.action,
      roles: s.roles,
      branch: s.branch,
      text: s.text,
      expected:
        i > 0 && run.steps[i - 1].expected === true
          ? run.steps[i - 1].values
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
export function followAction(editor, key, role, ordinal = 0) {
  const doc = editor.state.doc,
    { clean, heads } = parse(doc.toString());
  let actor = "",
    active = false,
    target;
  for (const i of heads.keys()) {
    const line = clean[i];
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
      if (["guard", "enabled"].includes(role) && /^\s+when\b/.test(line)) {
        target = i;
        break;
      }
      if (
        ["write", "helper", "call", "ensures", "commit"].includes(role) &&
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

export function showSource(panel, report, key, frame, editor) {
  panel.replaceChildren();
  const sites =
    report && Object.hasOwn(report.actions, key) ? report.actions[key] : [];
  panel.hidden = !sites.length || !frame;
  if (panel.hidden) return;
  const title = document.createElement("strong");

  const links = document.createElement("div"),
    snippet = document.createElement("pre");
  panel.append(title, links, snippet);
  const roles = frame.roles ?? ["action", "commit", "enabled", "ensures"];
  const ordered = [...new Set([...roles, ...sites.map((s) => s.role)])].flatMap(
    (role) => {
      const matches = sites.filter((s) =>
        s.role === role && (!s.branch || !frame.branch || s.branch === frame.branch)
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
      buttons.forEach((b) =>
        b.setAttribute("aria-pressed", String(b === button)),
      );
      snippet.replaceChildren();
      const { path, lines } = report.files[site.file ?? 0];
      title.textContent = [path.split(/[\\/]/).at(-1), report.implementation, key]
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
        num.textContent = n;
        row.append(num);
        const chars = Array.from(lines[n - 1]);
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
        snippet.querySelector("mark").offsetTop - snippet.clientHeight / 3,
      );
      snippet.scrollLeft = Math.max(
        0,
        snippet.querySelector("mark").offsetLeft - 90,
      );
      const ordinal = sites.filter(
        (s) => s.role === site.role && s.line < line,
      ).length;
      followAction(editor, key, site.role, Number.isInteger(site.field) ? site.field : ordinal);
    };
    links.append(button);
    return button;
  });
  buttons[0].click();
}
