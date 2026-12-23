import { atIndex, elementOf, hasKey, required } from "./guards.ts";
import type * as T from "./types.ts";
export type View = ReturnType<typeof appearance>;
export interface Rule {
  line: number;
  end: number;
  start: number;
  target: string;
  kind: string;
  expression?: string;
  options?: Record<string, string>;
  widget?: string;
  show?: string;
}
import { groupEditor } from "./grouping.ts";
import { parse } from "./machine.ts";

const palette = {
  slate: "muted",
  blue: "cyan",
  green: "go",
  amber: "slow",
  yellow: "slow",
  red: "stop",
  orange: "error",
  mint: "mint",
};
export function ink(name: unknown) {
  if (typeof name !== "string" || !name) return "";
  if (hasKey(palette, name)) return "var(--" + palette[name] + ")";
  if (/^#(?:[\da-f]{3}|[\da-f]{6})$/i.test(name))
    return "color-mix(in srgb, " + name + " 68%, var(--text))";
  return "";
}
export function appearance(doc: T.ParsedSpec) {
  const types: Map<string, string[]> = new Map(),
    variables: Map<string, string> = new Map(),
    actions: Set<string> = new Set(),
    rules: Rule[] = [];
  let start,
    end,
    owner = "",
    inView = false;
  for (const [i, s] of doc.clean.entries()) {
    if (doc.continuation.has(i)) continue;
    if (/^\S/.test(s)) {
      owner = s.match(/^actor\s+(\w+)/)?.[1] || "";
      inView = /^view\s*:$/.test(s);
      if (inView) {
        start = i;
        end = i + 1;
      }
    }
    const type = s.match(/^type\s+(\w+)\s*=\s*(\w+(?:\s*\|\s*\w+)*)$/);
    if (type) types.set(atIndex(type, 1), atIndex(type, 2).split(/\s*\|\s*/));
    const prefix = owner ? owner + "." : "";
    const decl = s.match(/^\s*var\s+(\w+)\s*:\s*([\w.]+)/);
    if (decl) variables.set(prefix + atIndex(decl, 1), atIndex(decl, 2));
    const action = s.match(/^\s*action\s+(\w+)/);
    if (action) actions.add(prefix + atIndex(action, 1));
    if (!inView || !s || i === start) continue;
    end = doc.heads.get(i) ?? i + 1;
    const text = doc.clean.slice(i, end).join(" ").trim();
    const cond = text.match(/^state\s+when\s+(.+)\s+as\s+colour\s+"([^"]*)"$/);
    const style = text.match(
      /^([\w.[\]]+)\s+as\s+((?:state |chip )?colours|transition)\s*\{(.*)\}$/,
    );
    const meta = { line: i, end, start: required(start, "start") };
    const layout = text.match(/^(graph|"[^"]+")\s+as\s+positions\s*\{/);
    if (layout)
      rules.push({ ...meta, kind: "positions", target: atIndex(layout, 1) });
    const group = text.match(/^group\s+(\w+)\s*=\s*(.+)$/);
    if (group)
      rules.push({
        ...meta,
        kind: "group",
        target: atIndex(group, 1),
        expression: atIndex(group, 2).trim(),
      });
    if (cond)
      rules.push({
        ...meta,
        kind: "condition",
        target: atIndex(cond, 1),
        options: { colour: atIndex(cond, 2) },
      });
    if (style) {
      const [, target, widget, map] = style;
      if (!target || !widget || map == null) continue;
      const options = Object.fromEntries(
        [...map.matchAll(/(-?[\w.]+)\s*:\s*"([^"]*)"/g)].map((x) => [
          atIndex(x, 1),
          atIndex(x, 2),
        ]),
      );
      const kind =
        widget === "transition"
          ? "transition"
          : widget === "colours"
            ? "type"
            : "variable";
      rules.push({ ...meta, target, kind, options, widget });
    }
  }
  return { types, variables, actions, rules, start, end };
}
export function styles(
  doc: import("./machine.ts").ParsedSpec,
  hints?: {
    targets: string[];
    widget: string[];
    options: Record<string, string>;
    show: string | null;
  }[],
) {
  const { variables, rules } = appearance(doc);
  const byType = new Map<string, Record<string, string>>(),
    byVar = new Map<string, Record<string, string>>(),
    transitions = new Map<string, string>(),
    legend = [];
  const entries = hints
    ? hints.flatMap((h) =>
        h.targets.map((target) => ({
          target,
          widget: h.widget.join(" "),
          options: h.options,
          show: h.show,
        })),
      )
    : rules;
  for (const { target, widget, options = {}, show } of entries) {
    if (widget === "transition") transitions.set(target, options.colour ?? "");
    else if (widget === "colours") byType.set(target, options);
    else if (widget === "state colours" || widget === "chip colours")
      byVar.set(target, options);
    else if (widget !== "colour") continue;
    for (const [key, name] of Object.entries(options))
      if (ink(name))
        legend.push([
          show || (widget === "transition" ? target : target + " · " + key),
          ink(name),
        ]);
  }
  const normalize = (name: string) => name.replace(/\[\d+\]/g, "");
  const variable = (name: string, v: unknown) =>
    ink((byVar.get(name) ?? byVar.get(normalize(name)))?.[String(v)]);
  const type = (name: string, v: unknown) =>
    ink(byType.get(variables.get(normalize(name)) ?? "")?.[String(v)]);
  function state(s: T.GraphState) {
    if (ink(s.colour)) return ink(s.colour);
    const fields = [
      ...Object.entries(s.globals ?? {}),
      ...(s.actors ?? []).flatMap((a) =>
        Object.entries(a.vars).map(([k, v]) => [a.copy + "." + k, v] as const),
      ),
    ];
    for (const target of [...byVar.keys()].reverse()) {
      for (const [name, v] of fields) {
        if (name !== target && normalize(name) !== target) continue;
        const color = variable(name, v.v);
        if (color) return color;
      }
    }
    // A shared palette alone cannot identify a composite state with mixed values.
    const colors = new Set(
      fields.map(([name, v]) => type(name, v.v)).filter(Boolean),
    );
    if (colors.size === 1) return colors.values().next().value;
    return "";
  }
  return {
    legend,
    state,
    field: (name: string, v: unknown) => variable(name, v) || type(name, v),
    // A `show` line has no declared type, but no two enum types share a value.
    shown: (name: string, v: string) =>
      variable(name, v) ||
      (/^[A-Za-z_]/.test(v)
        ? [...byType.values()].map((c) => ink(c[v])).find(Boolean)
        : ""),
    edge: (name: string) =>
      ink(
        transitions.get(name) ??
          transitions.get(normalize(name)) ??
          transitions.get(name.split(".").at(-1) ?? ""),
      ),
  };
}
export function prepare(model: T.Model, source: string) {
  model.styles = styles(parse(source), model.view);
}

export function update(
  doc: T.ParsedSpec,
  view: View,
  rule: Rule | null | undefined,
  text: string,
) {
  const lines = doc.lines.slice();
  if (rule?.line != null) {
    const { line, end } = rule;
    const comments = lines
      .slice(line, end)
      .map((s, j) => s.slice(atIndex(doc.clean, line + j).length))
      .filter((s) => s.trim());
    const indent = required(
      atIndex(lines, line).match(/^\s*/),
      "lines[line].match(/^\\s*/)",
    )[0];
    const replacement = text ? [indent + text + (comments.shift() || "")] : [];
    lines.splice(
      line,
      end - line,
      ...replacement,
      ...comments.map((c) => indent + c.trim()),
    );
    const last = doc.top.find((i) => i > rule.start) ?? doc.lines.length;
    if (
      !text &&
      !doc.clean
        .slice(rule.start + 1, last)
        .some(
          (s, i) =>
            s && (rule.start + 1 + i < line || rule.start + 1 + i >= end),
        )
    ) {
      const tail = atIndex(lines, rule.start)
        .slice(atIndex(doc.clean, rule.start).length)
        .trim();
      lines.splice(rule.start, 1, ...(tail ? [tail] : []));
    }
  } else if (view.start != null) {
    const indent =
      lines
        .slice(view.start + 1, view.end)
        .find((s) => s.trim())
        ?.match(/^\s+/)?.[0] || "    ";
    lines.splice(required(view.end, "view.end"), 0, indent + text);
  } else {
    if (lines.at(-1)?.trim()) lines.push("");
    lines.push("view:", "    " + text);
  }
  return lines.join("\n");
}
export function panel(
  root: HTMLElement,
  doc: T.ParsedSpec,
  editor: T.StudioEditor,
  icon: T.Icon,
  info: T.BuilderState,
  model: T.Fields | null,
) {
  const view = appearance(doc);
  const scroll = root.scrollTop;
  root.innerHTML = `<div class="paletteHeader"><b>Appearance</b><small>Saved in the view block</small><div class="space"></div><button title="Undo appearance edit">${icon("RotateCcw")}</button><button title="Redo appearance edit">${icon("RotateCcw")}</button></div>
  <section><b>Type palettes</b><small>Shared by variables of the same type.</small></section>
  <section><b>State colours</b><small>Override a type palette for a variable.</small></section>
  <section><b>Transitions</b><small>Colour an action’s line, arrow and label.</small></section>
  <section><b>Conditions</b><small>The last matching condition wins.</small></section>
  <section id="groupRules"><b>State groups</b><small>Add levels to nest values, actor states or expressions. The first rule opens by default.</small></section>`;
  const [undo, redo] = root.querySelectorAll<HTMLButtonElement>(
    ".paletteHeader button",
  );
  if (!undo || !redo) return;
  undo.onclick = () => editor.undo();
  redo.onclick = () => editor.redo();
  const sections = root.querySelectorAll("section");
  const save = (rule: Rule | null | undefined, text: string) => {
    editor.apply(update(doc, view, rule, text));
  };
  function row(section: HTMLElement, rule?: { line: number } | null) {
    const el = document.createElement("div");
    el.className = "appearanceRow";
    if (rule?.line != null) {
      el.dataset.line = String(rule.line);
      const line = document.createElement("button");
      line.title = "Show in editor";
      line.textContent = "L" + (rule.line + 1);
      line.onclick = () => {
        editor.jump(rule.line + 1);
      };
      el.append(line);
    }
    section.append(el);
    return el;
  }
  function dropdown(
    el: HTMLElement,
    title: string,
    values: Iterable<string>,
    current: string,
    change: (value: string) => void,
  ) {
    const select = document.createElement("select");
    select.setAttribute("aria-label", title);
    for (const v of new Set<string>(values))
      select.add(new Option(v || "Default", v));
    select.value = current;
    select.onchange = () => {
      change(select.value);
    };
    el.append(select);
    return select;
  }
  function swatch(
    el: HTMLElement,
    name: string,
    current: string,
    change: (value: string) => void,
  ) {
    const input = document.createElement("input");
    input.type = "color";
    input.title = "Custom colour for " + name;
    input.setAttribute("aria-label", input.title);
    input.style.setProperty("--swatch", ink(current) || "var(--edge)");
    input.value = /^#[\da-f]{6}$/i.test(current)
      ? current
      : /^#[\da-f]{3}$/i.test(current)
        ? current.replace(/[\da-f]/gi, (c) => c + c)
        : "#6896ac";
    input.onchange = () => {
      change(input.value);
    };
    el.append(input);
    dropdown(
      el,
      "Colour for " + name,
      ["", ...Object.keys(palette), current],
      current,
      change,
    );
  }
  function label(el: HTMLElement, text: string) {
    const span = document.createElement("span");
    span.textContent = text;
    span.title = text;
    el.append(span);
  }
  for (const [i, kind] of ["type", "variable", "transition"].entries()) {
    const section = atIndex(sections, i),
      rules = view.rules.filter((r) => r.kind === kind);
    const choices =
      i === 0
        ? view.types.keys()
        : i === 1
          ? view.variables.keys()
          : view.actions;
    const targets = [...new Set([...choices, ...rules.map((r) => r.target)])];
    if (!targets.length) {
      section.insertAdjacentHTML(
        "beforeend",
        "<small>No " +
          atIndex(["enum types", "variables", "actions"], i) +
          " declared yet.</small>",
      );
      continue;
    }
    if (i === 2) {
      for (const target of targets) {
        const rule = rules.findLast((r) => r.target === target);
        const el = row(section, rule);
        label(el, target);
        swatch(el, target, rule?.options?.colour || "", (v) => {
          save(rule, v ? target + ' as transition {colour: "' + v + '"}' : "");
        });
      }
      continue;
    }
    const current = targets.includes(info[`${kind}Target`] ?? "")
      ? required(info[`${kind}Target`], "info[`${kind}Target`]")
      : (rules[0]?.target ?? atIndex(targets, 0));
    dropdown(
      section,
      i ? "State variable to colour" : "Type to colour",
      targets,
      current,
      (v) => {
        info[`${kind}Target`] = v;
        panel(root, doc, editor, icon, info, model);
      },
    );
    const rule = rules.findLast((r) => r.target === current);
    const type = i ? view.variables.get(current) : current;
    const keys =
      view.types.get(type ?? "") ?? (type === "bool" ? ["true", "false"] : []);
    const write = (key: string, v: string) => {
      const map = { ...rule?.options, [key]: v };

      const entries = Object.entries(map)
        .filter(([k]) => v || k !== key)
        .map(([k, c]) => k + ': "' + c + '"');
      save(
        rule,
        entries.length
          ? current +
              " as " +
              (rule?.widget ?? (i ? "state colours" : "colours")) +
              " {" +
              entries.join(", ") +
              "}"
          : "",
      );
    };
    for (const key of new Set([...keys, ...Object.keys(rule?.options ?? {})])) {
      const el = row(section, rule);
      label(el, key);
      swatch(el, current + " · " + key, rule?.options?.[key] || "", (v) => {
        write(key, v);
      });
    }
    if (!keys.length) {
      const el = row(section);
      el.innerHTML =
        '<input placeholder="Value" aria-label="State value"><button>+ Add value</button>';
      elementOf(el.lastElementChild, HTMLButtonElement).onclick = () => {
        const key = elementOf(
          el.firstElementChild,
          HTMLInputElement,
        ).value.trim();
        if (/^(?:-?\d+|[a-zA-Z_][\w.]*)$/.test(key)) write(key, "blue");
        else elementOf(el.firstElementChild, HTMLInputElement).focus();
      };
    }
  }
  for (const rule of [
    ...view.rules.filter((r) => r.kind === "condition"),
    null,
  ]) {
    const el = row(atIndex(sections, 3), rule);
    const input = document.createElement("input");
    input.placeholder = "Condition, e.g. count == 0";
    input.setAttribute("aria-label", rule ? "Condition" : "New condition");
    input.value = rule?.target ?? "";
    el.append(input);
    let colour = rule?.options?.colour ?? "amber";
    const commit = () => {
      const condition = input.value.trim();
      if (!condition) {
        input.focus();
        return;
      }
      save(rule, "state when " + condition + ' as colour "' + colour + '"');
    };
    swatch(el, "condition", colour, (v) => {
      if (!v && rule) {
        save(rule, "");
        return;
      }
      colour = v || "amber";
      required(
        el.querySelector<HTMLInputElement>("[type=color]"),
        "[type=color]",
      ).style.setProperty("--swatch", ink(colour));
      if (rule) commit();
    });
    const button = document.createElement("button");
    button.textContent = rule ? "Remove" : "+ Add";
    button.onclick = () => {
      if (rule) save(rule, "");
      else commit();
    };
    el.append(button);
    input.onkeydown = (e) => {
      if (e.key === "Enter") commit();
    };
    if (rule) input.onchange = commit;
  }
  groupEditor(atIndex(sections, 4), view, model, row, save);
  root.scrollTop = scroll;
}
