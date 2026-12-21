import { atIndex, required } from "./guards.ts";
import type * as T from "./types.ts";
import type { Rule, View } from "./appearance.ts";
// Both pickers use the same source expressions for variables and actor copies.
export function choices(model: T.Fields) {
  const rows: [string, string][] = model.globals.map((v) => [
    "Variables",
    v.name,
  ]);
  for (const actor of model.actors)
    for (const copy of actor.copies) {
      rows.push(["Actor states", copy]);
      for (const field of actor.vars)
        rows.push(["Actor fields", copy + "." + field.name]);
    }
  return rows;
}

function options(select: HTMLSelectElement, items: string[][]) {
  const groups = new Map<string, HTMLOptGroupElement>();
  for (const [category, value, title] of items) {
    if (!category || value == null) continue;
    if (!groups.has(category)) {
      const g = document.createElement("optgroup");
      g.label = category;
      groups.set(category, g);
      select.append(g);
    }
    const option = new Option(title ?? value, value);
    required(groups.get(category), "groups.get(category)").append(option);
  }
}
export function groupPicker(
  canvas: HTMLElement,
  model: T.Model,
  current: string,
  change: (key: string) => void,
  edit: (key: string) => void,
) {
  const root = document.createElement("div");
  root.className = "groupPicker";
  root.innerHTML =
    '<label>Group by <select aria-label="Group by"></select></label><button>Manage groups</button>';
  const select = required(root.querySelector("select"), "select");
  select.add(
    new Option(model.check.graph ? "Individual states" : "State ID ranges", ""),
  );
  const rules = model.view.filter((h) => h.widget[0] === "group");
  options(select, [
    ...rules.map((h) => [
      "View groups",
      "@" + atIndex(h.targets, 0),
      atIndex(h.targets, 0),
    ]),
    ...choices(model),
  ]);
  select.value = current;
  select.onchange = () => {
    change(select.value);
  };
  required(root.querySelector("button"), "button").onclick = () => {
    edit(current);
  };
  canvas.prepend(root);
}

// Only split commas between levels. Tuples, calls and collections are one key.
function splitLevels(text: string) {
  const parts = [];
  let start = 0,
    depth = 0,
    binding = false;
  for (const m of text.matchAll(
    /"(?:\\.|[^"\\])*"|[()[\]{},]|\b(?:all|some|each|count|sum|map|in)\b/g,
  )) {
    const t = m[0];
    if ("([{".includes(t)) depth++;
    else if (")]}".includes(t)) depth--;
    else if (!depth) {
      if (
        t !== "in" &&
        /^\s+\w+\s*(?:,|\bin\b)/.test(text.slice(m.index + t.length))
      )
        binding = true;
      if (t === "in") binding = false;
      if (t === "," && !binding) {
        parts.push(text.slice(start, m.index).trim());
        start = m.index + 1;
      }
    }
  }
  parts.push(text.slice(start).trim());
  return parts;
}
export function groupEditor(
  section: HTMLElement,
  view: View,
  model: T.Fields | null,
  row: (section: HTMLElement, rule?: Rule | null) => HTMLDivElement,
  save: (rule: Rule | null, text: string) => void,
) {
  const rules = view.rules.filter((r) => r.kind === "group");
  const items = model
    ? choices(model)
    : Array.from<string>(view.variables.keys())
        .filter((k) => !k.includes("."))
        .map((k) => ["Variables", k]);
  for (const rule of [...rules, null]) {
    const el = row(section, rule);
    el.classList.add("groupRule");
    const fields = document.createElement("div");
    const name = document.createElement("input");
    name.placeholder = "Group name";
    name.setAttribute("aria-label", rule ? "Group name" : "New group name");
    name.value = rule?.target ?? "";
    const rows = document.createElement("div");
    const add = document.createElement("button");
    add.textContent = "+ Add level";
    add.className = "addLevel";
    fields.append(name, rows, add);
    const sources = splitLevels(rule?.expression ?? "");
    function renderLevels() {
      rows.replaceChildren();
      sources.forEach((value, i) => {
        const line = document.createElement("div");
        line.className = "groupLevel";
        const caption = document.createElement("small");
        caption.textContent = i ? "Then by · " + (i + 1) : "Group by · 1";
        const source = document.createElement("select");
        const expr = document.createElement("textarea");
        const prefix = i ? "Level " + (i + 1) : rule ? "Group" : "New group";
        source.setAttribute("aria-label", prefix + " source");
        expr.setAttribute("aria-label", prefix + " expression");
        source.add(new Option("Custom expression", ""));
        options(source, items);
        source.value = items.some(([, v]) => v === value) ? value : "";
        expr.placeholder = "Lucid expression, e.g. count > 0";
        expr.rows = 2;
        expr.spellcheck = false;
        expr.value = value;
        expr.hidden = !!source.value;
        source.onchange = () => {
          if (source.value) expr.value = sources[i] = source.value;
          expr.hidden = !!source.value;
          if (!expr.hidden) expr.focus();
        };
        expr.oninput = () => {
          sources[i] = expr.value;
          expr.setCustomValidity("");
        };
        const tools = document.createElement("div");
        tools.append(caption);
        function control(
          label: string,
          symbol: string,
          disabled: boolean,
          fn: () => void,
        ) {
          const b = document.createElement("button");
          b.title = label;
          b.setAttribute("aria-label", label);
          b.textContent = symbol;
          b.disabled = disabled;
          b.onclick = () => {
            fn();
            renderLevels();
          };
          tools.append(b);
        }
        if (sources.length > 1) {
          control(
            "Move level " + (i + 1) + " up",
            "↑",
            !i,
            () =>
              ([sources[i - 1], sources[i]] = [
                atIndex(sources, i),
                atIndex(sources, i - 1),
              ]),
          );
          control(
            "Move level " + (i + 1) + " down",
            "↓",
            i === sources.length - 1,
            () =>
              ([sources[i + 1], sources[i]] = [
                atIndex(sources, i),
                atIndex(sources, i + 1),
              ]),
          );
          control("Remove level " + (i + 1), "×", false, () =>
            sources.splice(i, 1),
          );
        }
        line.append(tools, source, expr);
        rows.append(line);
      });
    }
    renderLevels();
    add.onclick = () => {
      sources.push("");
      renderLevels();
      required(
        required(rows.lastElementChild, "rows.lastElementChild").querySelector(
          "select",
        ),
        "select",
      ).focus();
    };
    const actions = document.createElement("div");
    const submit = document.createElement("button");
    submit.textContent = rule ? "Apply" : "+ Add group";
    submit.onclick = () => {
      const key = name.value.trim();
      name.setCustomValidity(
        !/^[A-Za-z_]\w*$/.test(key)
          ? "Use an identifier such as ClientPhase."
          : rules.some((r) => r !== rule && r.target === key)
            ? "Choose a unique group name."
            : "",
      );
      if (!name.reportValidity()) return;
      const values = sources.map((v) => v.trim());
      const bad = values.findIndex((v) => !v || splitLevels(v).length > 1);
      if (bad >= 0) {
        const input = required(
          atIndex(rows.children, bad).querySelector("textarea"),
          "textarea",
        );
        input.setCustomValidity(
          "Enter one expression. Use Add level for another key or parentheses for a tuple.",
        );
        input.reportValidity();
        return;
      }
      const rhs = values
        .map((value) =>
          value.includes("\n")
            ? "(\n        " + value.split("\n").join("\n        ") + "\n    )"
            : value,
        )
        .join(", ");
      save(rule, "group " + key + " = " + rhs);
    };
    name.oninput = () => {
      name.setCustomValidity("");
    };
    name.onkeydown = (e) => {
      if (e.key === "Enter") submit.click();
    };
    actions.append(submit);
    if (rule) {
      const remove = document.createElement("button");
      remove.textContent = "Remove";
      remove.onclick = () => {
        save(rule, "");
      };
      actions.append(remove);
    }
    el.append(fields, actions);
  }
}
