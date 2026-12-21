import { atIndex, hasKey, required } from "./guards.ts";
import type * as T from "./types.ts";
import type { Machine } from "./machine.ts";
import type { SourceSpan as Span } from "./editor.ts";
import { renamePlan } from "./rename.ts";
import { bindDeclaration, editDeclaration } from "./inline.ts";
import { panel, appearance, styles, ink } from "./appearance.ts";
import { diagram, routePath } from "./diagram.ts";
import {
  sourceSpan,
  selectVisual,
  boardTargets,
  panToNode,
} from "./selection.ts";
import { createExpressions } from "./expressions.ts";
import { badge } from "./problem-ui.ts";
import { createFlow, markFlow } from "./flow.ts";
import { systemModel, arrangeSystem, fitSystem } from "./system-model.ts";
import { drawSystem } from "./system-view.ts";
import { systemForms } from "./system-forms.ts";
import {
  parse,
  propertyName,
  replaceName,
  code,
  insertBlock,
  updateEdge,
  removeLines,
} from "./machine.ts";

export function createBuilder({
  createWorker,
  $,
  esc,
  icon,
  modal,
  dialog,
  toast,
  getEditor,
  showBuilder,
  showPositions,
}: T.UI & {
  createWorker: () => Worker;
  showBuilder: () => void;
  showPositions: (target: string) => void;
}) {
  const root = $("builder");
  const button = (id: string, symbol: string, title: string, label = "") =>
    `<button id="${id}" title="${title}">${icon(symbol)}${label}</button>`;
  root.innerHTML = `<div class="modes"><button id="statesMode">State machine</button><button id="systemMode">System</button><button id="flowMode">Flow</button><button id="exprModeTab">Expressions</button><button id="appearanceMode">Appearance</button><small id="summary"></small></div><div class="tools"><button id="addActor">+ Actor</button><button id="addChannel">+ Channel</button><button id="addProcess">+ Process</button>
    <select id="machine" aria-label="State variable"></select>
    ${button("newState", "Plus", "Click or drag onto the canvas", "State")}
    ${button("newRule", "Flag", "Add a property", "Property")}
    <div class="space"></div>
    ${button("undoEdit", "RotateCcw", "Undo source edit")}
    ${button("redoEdit", "RotateCcw", "Redo source edit")}
    ${button("wide", "Maximize", "Expand or restore builder")}
  </div>
  <div id="declarations"></div><div id="appearance"></div><div id="expressions"></div><div id="flow"></div><div id="board"><div id="world"></div><div id="empty"></div>
    <div id="dock">${button("arrange", "Workflow", "Auto arrange")}${button("shrink", "Minus", "Zoom out")}<button id="center" title="Fit to screen"></button>${button("grow", "Plus", "Zoom in")}</div>
  </div>
  <div id="hint"></div>`;
  const board = $("board"),
    world = $("world"),
    select = $("machine");
  let groupModel: T.Fields | null,
    reachable: { source: string; states: T.GraphState[] } | null,
    colors: ReturnType<typeof styles>,
    file: T.Draft,
    doc: T.ParsedSpec,
    m: Machine | T.SystemModel | undefined,
    layout: T.Board,
    drag:
      | ({
          kind: string;
          name: string | undefined;
          id: number;
          start: T.Point | null;
          origin: T.Point;
          moved?: boolean;
          step?: HTMLElement;
        } & T.Point)
      | null,
    connecting: string | null;
  let navigationReady = false;
  const layouts = new WeakMap<T.Draft, T.BuilderState>();
  function layoutState(draft: T.Draft) {
    const state = layouts.get(draft);
    if (state) return state;
    const initial: T.BuilderState = { views: new Map() };
    layouts.set(draft, initial);
    return initial;
  }
  const expr = createExpressions({
    $,
    icon,
    esc,
    modal,
    dialog,
    getEditor,
    createWorker,
    toast,
  });
  function openExpressions(line?: number) {
    const info = layoutState(file);
    info.styling = false;
    info.expr = true;
    info.flow = false;
    if (line === undefined) delete info.targetLine;
    else info.targetLine = line;
    sync(file);
  }
  $("exprModeTab").onclick = () => {
    openExpressions();
  };
  let system: T.SystemModel,
    navigation = 0;
  function sync(next: T.Draft) {
    navigation++;
    const changed = !navigationReady || file !== next;
    navigationReady = true;
    file = next;
    const info = layoutState(file);
    doc = parse(file.source);
    if (changed) groupModel = null;
    if (changed || reachable?.source !== file.source) reachable = null;
    colors = styles(doc);
    root.classList.toggle("styling", !!info.styling);
    $("appearanceMode").onclick = () => {
      info.styling = true;
      sync(file);
    };
    const old = m;
    const prior = system;
    system = systemModel(doc);
    if (!changed) {
      const points = info.views.get("@system")?.points;
      for (const node of system.nodes) {
        const before = prior.nodes.find(
          (n) => n.kind === node.kind && n.line === node.line,
        );
        if (!before || before.name === node.name || system.node(before.name))
          continue;
        if (info.owner === before.name) info.owner = node.name;
        if (points?.has(before.name)) {
          points.set(
            node.name,
            required(points.get(before.name), "points.get(before.name)"),
          );
          points.delete(before.name);
        }
      }
      if (old && !old.system) {
        const nextMachine = doc.machines.find((n) => n.line === old.line);
        if (nextMachine && nextMachine.states.length === old.states.length) {
          const points = info.views.get(old.name)?.points;
          for (const [i, key] of old.states.entries()) {
            const next = atIndex(nextMachine.states, i);
            if (
              points?.has(key) &&
              !nextMachine.states.includes(key) &&
              !old.states.includes(next)
            ) {
              points.set(next, required(points.get(key), "points.get(key)"));
              points.delete(key);
            }
          }
        }
        if (
          nextMachine &&
          nextMachine.name !== old.name &&
          !doc.machines.some((n) => n.name === old.name)
        ) {
          info.name = nextMachine.name;
          const previous = info.views.get(old.name);
          if (previous) info.views.set(info.name, previous);
        }
      }
    }
    const active =
      info.flow ||
      (info.system ?? (!doc.machines.length && system.nodes.length > 0));
    root.classList.toggle("system", active);
    $("summary").textContent = active
      ? system.actors.length +
        " actor" +
        (system.actors.length === 1 ? "" : "s") +
        " · " +
        system.channels.length +
        " channel" +
        (system.channels.length === 1 ? "" : "s")
      : "";
    $("statesMode").onclick = () => {
      info.styling = false;
      info.expr = false;
      info.flow = false;
      info.system = false;
      sync(file);
    };
    $("systemMode").onclick = () => {
      info.styling = false;
      info.expr = false;
      info.flow = false;
      info.system = true;
      sync(file);
    };
    root.classList.toggle("flowing", !!info.flow || !!info.expr);
    root.classList.toggle("expressing", !!info.expr);
    $("flowMode").onclick = () => {
      openFlow();
    };
    m = active
      ? system
      : (doc.machines.find((v) => v.name === info.name) ?? doc.machines[0]);
    select.replaceChildren(
      ...doc.machines.map((v) => new Option(v.name, v.name)),
      new Option("+ Variable", ""),
    );
    select.value = m?.name ?? "";
    if (m) {
      if (!m.system) info.name = m.name;
      if (!info.views.has(m.name))
        info.views.set(m.name, { points: new Map(), x: 0, y: 0, z: 1 });
      layout = required(info.views.get(m.name), "info.views.get(m.name)");
      if (m.system) {
        if (
          !layout.points.size ||
          (old?.system &&
            m.nodes.some(
              (n) =>
                (old.nodes.find((o) => o.line === n.line)?.width ?? n.width) <
                n.width,
            ))
        )
          arrange();
        else
          for (const n of m.nodes) {
            if (layout.points.has(n.name)) continue;
            let x = n.kind === "channel" ? 288 : 0,
              y = 0;
            if (n.kind === "actor" && m.actors.indexOf(n) % 2) x = 576;
            while (
              m.nodes.some((o) => {
                const p = layout.points.get(o.name);
                return (
                  p &&
                  Math.abs(p.x - x) < (n.width + o.width) / 2 + 16 &&
                  Math.abs(p.y - y) < (o.height + n.height) / 2 + 32
                );
              })
            )
              y += 185;
            layout.points.set(n.name, { x, y });
          }
      } else if (
        !layout.points.size ||
        (layout.drawing && layout.signature !== signature())
      )
        arrange();
      else
        for (const name of m.states)
          if (!layout.points.has(name)) layout.points.set(name, freePoint());
      if (
        changed ||
        old?.name !== m.name ||
        old.states.length !== m.states.length ||
        (!m.system &&
          m.states.some(
            (name, i) => cardWidth(name) !== cardWidth(old.states[i] ?? ""),
          )) ||
        (m.system &&
          m.nodes.some(
            (n) =>
              (old.system ? old.node : undefined)?.(n.name)?.height !==
                n.height ||
              (old.system ? old.node : undefined)?.(n.name)?.width !== n.width,
          )) ||
        old.edges.length !== m.edges.length
      )
        fit();
    }
    connecting = null;
    drag = null;
    paint();
    return doc;
  }
  select.onchange = () => {
    if (!select.value) {
      select.value = m?.name ?? "";
      stateForm(undefined, undefined, true);
    } else {
      layoutState(file).name = select.value;
      sync(file);
    }
  };
  $("wide").onclick = () => document.body.classList.toggle("wide");
  $("undoEdit").onclick = () => getEditor().undo();
  $("redoEdit").onclick = () => getEditor().redo();
  document.addEventListener("keydown", (e) => {
    if (!(e.target instanceof Element)) return;

    if (
      e.defaultPrevented ||
      dialog.open ||
      !$("preview").classList.contains("building")
    )
      return;
    if (e.key === "Escape") {
      connecting = null;
      drag = null;
      document.getElementById("ghost")?.remove();
      selectVisual(getEditor(), null, null);
      paint();
      document.body.classList.remove("wide");
    }
    if (
      (e.ctrlKey || e.metaKey) &&
      e.key === "z" &&
      !e.target.closest<HTMLElement>(".cm-editor")
    ) {
      e.preventDefault();
      if (e.shiftKey) getEditor().redo();
      else getEditor().undo();
    }
  });
  function apply(text: string) {
    dialog.close();
    getEditor().apply(text);
  }
  const field = (
    label: string,
    id: string,
    value: string,
    attrs = "required",
  ) =>
    `<label>${label}<input id="${id}" value="${esc(value)}" autocomplete="off" ${attrs}></label>`;
  const drop = (
    label: string,
    id: string,
    choices: string[],
    current: string,
  ) =>
    `<label>${label}<select id="${id}">${choices.map((v) => `<option ${current === v ? "selected" : ""}>${esc(v)}</option>`).join("")}</select></label>`;
  const buttons = (label: string, remove = false) =>
    `<small id="problem"></small><div class="formActions">${remove ? '<button type="button" id="remove">' + icon("Trash2") + "Delete</button>" : ""}<button class="primary">${label}</button></div>`;
  const error = (msg: string) => ($("problem").textContent = msg);
  const valid = (s: string) => /^[a-zA-Z_]\w*$/.test(s);
  const used = (name: string) =>
    doc.lines.some((s: string) => replaceName(s, name, "") !== s);
  function unique(base: string) {
    let name = base,
      i = 2;
    while (used(name)) name = base + i++;
    return name;
  }
  function focus(id: string) {
    const field = $(id);
    field.focus();
    if (
      field instanceof HTMLInputElement ||
      field instanceof HTMLTextAreaElement
    )
      field.select();
  }
  const showFlow = createFlow({
    openExpressions,
    $,
    icon,
    esc,
    modal,
    dialog,
    apply,
    field,
    buttons,
    error,
    getEditor,
    toast,
  });
  function openFlow(actor?: import("./system-model.ts").Actor) {
    const info = layoutState(file);
    info.styling = false;
    info.expr = false;
    info.flow = true;
    if (actor) info.owner = actor.name;
    dialog.close();
    sync(file);
  }
  const forms = systemForms({
    openExpressions,
    openFlow,
    $,
    esc,
    icon,
    modal,
    dialog,
    toast,
    getEditor,
    field,
    drop,
    buttons,
    apply,
    error,
    valid,
    unique,
    used,
    source: () => ({ m: system, doc, layout }),
  });
  $("addProcess").onpointerdown = (e) => {
    begin(e, "process");
  };
  $("addProcess").onclick = (e) => {
    if (!e.detail) forms.addProcess();
  };
  $("addProcess").title = "Drop on an actor to add a process or step";
  function stateForm(
    name?: string,
    point?: { x: number; y: number },
    fresh = !m,
  ) {
    if (m?.system) {
      const n = name ? m.node(name) : undefined;
      if (!n) return;
      if (n.kind === "actor") forms.actor(n);
      else forms.channel(n);
      return;
    }
    const machine = m;
    const initial = fresh || name === machine?.initial;
    modal(
      name ? "Edit state" : fresh ? "Create state variable" : "Add state",
      '<div class="fields">' +
        (fresh
          ? field("Variable", "variableName", unique("phase")) +
            field("Type", "typeName", unique("Phase"))
          : "") +
        field(
          "State name",
          "stateName",
          name || unique(fresh ? "idle" : "state"),
        ) +
        (!initial
          ? '<label class="check"><input type="checkbox" id="initial"> Make initial state</label>'
          : "<small>Initial state</small>") +
        (name
          ? "<small>Renaming updates matching identifiers throughout this spec. Strings and comments stay unchanged.</small>"
          : "") +
        buttons(name ? "Apply changes" : "Create state", !!name) +
        "</div>",
      () => {
        const next = $("stateName").value.trim();
        if (!valid(next))
          return error("Use an identifier such as idle or in_progress.");
        if (next !== name && used(next))
          return error("This identifier is already used.");
        if (fresh) {
          const variable = $("variableName").value.trim(),
            type = $("typeName").value.trim();
          if (
            !valid(variable) ||
            !valid(type) ||
            used(variable) ||
            used(type) ||
            new Set([next, variable, type]).size !== 3
          )
            return error("Choose three distinct, unused identifiers.");
          layoutState(file).name = variable;
          apply(
            insertBlock(
              doc,
              "type " +
                type +
                " = " +
                next +
                "\nvar " +
                variable +
                ": " +
                type +
                " = " +
                next,
              true,
            ),
          );
          return;
        }
        if (!machine) return;
        const plan =
          name &&
          renamePlan(
            doc,
            machine.decl,
            required(
              required(
                doc.variants.get(machine.decl),
                "doc.variants.get(machine.decl)",
              ).find((v) => v.name === name),
              "builder.ts value",
            ).col,
          );
        if (plan && "blocked" in plan) return error(plan.blocked);
        if (plan && name !== next && plan.error(next))
          return error(plan.error(next));
        const lines =
          plan && name !== next
            ? plan.render(next).split("\n")
            : doc.lines.slice();
        if (!name)
          lines[machine.decl] = atIndex(lines, machine.decl).replace(
            atIndex(doc.clean, machine.decl),
            atIndex(doc.clean, machine.decl) + " | " + next,
          );
        if (document.querySelector<HTMLInputElement>("#initial")?.checked)
          lines[machine.line] = atIndex(lines, machine.line).replace(
            /(=\s*)\w+/,
            "$1" + next,
          );
        layout.points.set(
          next,
          name
            ? required(layout.points.get(name), "layout.points.get(name)")
            : freePoint(point),
        );
        apply(lines.join("\n"));
      },
    );
    focus("stateName");
    if (name && machine)
      $("remove").onclick = () => {
        if (machine.states.length === 1)
          return error("Keep at least one state in this type.");
        const refs = doc.lines.flatMap((s, i) =>
          i !== machine.decl &&
          i !== machine.line &&
          replaceName(s, name, "") !== s
            ? [i + 1]
            : [],
        );
        if (refs.length)
          return error(
            "Remove references first on lines " + refs.join(", ") + ".",
          );
        const lines = doc.lines.slice(),
          others = machine.states.filter((v) => v !== name);
        lines[machine.decl] = atIndex(lines, machine.decl).replace(
          code(atIndex(lines, machine.decl)),
          code(atIndex(lines, machine.decl)).replace(
            /=.*/,
            "= " + others.join(" | "),
          ),
        );
        if (initial)
          lines[machine.line] = atIndex(lines, machine.line).replace(
            /(=\s*)\w+/,
            "$1" + atIndex(others, 0),
          );
        apply(lines.join("\n"));
      };
  }
  function transition(
    from: string,
    to: string,
    edge?: import("./machine.ts").Edge | T.SystemModel["edges"][number],
  ) {
    if (m?.system) {
      connecting = null;
      paint();
      forms.connect(from, to, edge && "actor" in edge ? edge : undefined);
      return;
    }
    if (!m || (edge && !("body" in edge))) return;
    const machine = m;
    connecting = null;
    paint();
    modal(
      edge ? "Edit transition" : "Connect states",
      '<div class="fields">' +
        field(
          "Action name",
          "actionName",
          edge?.name ??
            unique("To" + atIndex(to, 0).toUpperCase() + to.slice(1)),
        ) +
        '<div class="pair">' +
        drop("From", "from", m.states, from) +
        drop("To", "to", m.states, to) +
        "</div>" +
        field(
          "Additional condition",
          "guard",
          edge?.guard ?? "",
          'placeholder="Optional, e.g. count > 0"',
        ) +
        buttons(edge ? "Apply changes" : "Create transition", !!edge) +
        "</div>",
      () => {
        const name = $("actionName").value.trim(),
          guard = $("guard").value.trim();
        if (!valid(name) || (name !== edge?.name && used(name)))
          return error("Choose an unused action identifier.");
        if (guard.includes("#"))
          return error("Enter a condition without a comment.");
        const plan = edge && name !== edge.name && renamePlan(doc, edge.line);
        if (plan && "blocked" in plan) return error(plan.blocked);
        if (plan && plan.error(name)) return error(plan.error(name));
        const updated = plan ? parse(plan.render(name)) : doc;
        const text = updateEdge(
          updated,
          machine,
          edge ?? null,
          name,
          $("from").value,
          $("to").value,
          guard,
        );
        if (
          !parse(text)
            .machines.find((v) => v.name === machine.name)
            ?.edges.some((e) => e.name === name)
        )
          return error("Group alternatives in parentheses, e.g. (a or b).");
        apply(text);
      },
    );
    focus("actionName");
    if (edge)
      $("remove").onclick = () => {
        apply(removeLines(doc, [edge.line, ...edge.body]));
      };
  }
  $("newRule").onclick = () => {
    const active = m;
    if (!active) return;
    modal(
      "Add property",
      '<div class="fields">' +
        field(
          "Property name",
          "property",
          "Reach " + required(active.states.at(-1), "active.states.at(-1)"),
        ) +
        drop(
          "Check",
          "kind",
          ["possible", "always", "never", "eventually"],
          "possible",
        ) +
        drop(
          active.name + " equals",
          "target",
          active.states,
          required(active.states.at(-1), "active.states.at(-1)"),
        ) +
        buttons("Add property") +
        "</div>",
      () => {
        const title = $("property").value.trim();
        if (!title || /["\\]/.test(title))
          return error("Use a name without quotes or backslashes.");
        apply(
          insertBlock(
            doc,
            'expect "' +
              title +
              '": ' +
              $("kind").value +
              " " +
              active.name +
              " == " +
              $("target").value,
          ),
        );
      },
    );
    focus("property");
  };

  // Positions are per file and state variable, in world coordinates.
  const cardWidth = (name: string) => Math.max(142, 58 + name.length * 9.2);
  function arrange() {
    if (!m) return;
    const states = m.states;
    if (m.system) {
      arrangeSystem(m, layout);
      return;
    }
    const drawing = diagram(
      m.states.map((name) => ({ width: cardWidth(name), height: 74 })),
      m.edges.map((e) => ({
        from: states.indexOf(e.from),
        to: states.indexOf(e.to),
        label: e.name,
      })),
      true,
    );
    m.states.forEach((name, i) =>
      layout.points.set(name, atIndex(drawing.nodes, i)),
    );
    layout.drawing = drawing;
    layout.signature = signature();
  }
  function signature() {
    if (!m) return "";
    return JSON.stringify([
      m.states,
      m.edges.map((e) => [e.from, e.to, e.name]),
    ]);
  }
  function freePoint(preferred?: { x: number; y: number }) {
    const taken = (m?.states ?? [])
      .map((k) => layout.points.get(k))
      .filter((p) => p !== undefined);
    const fits = ({ x, y }: T.Point) =>
      taken.every((p) => Math.abs(p.x - x) > 175 || Math.abs(p.y - y) > 100);
    if (preferred && fits(preferred)) return preferred;
    if (taken.length === 1)
      return { x: atIndex(taken, 0).x + 300, y: atIndex(taken, 0).y };
    for (let radius = 0; ; radius += 108) {
      for (let i = 0; i < 12; i++) {
        const x = Math.sin((i * Math.PI) / 6) * radius,
          y = Math.cos((i * Math.PI) / 6) * radius;
        if (fits({ x, y })) return { x, y };
      }
    }
  }
  function transform() {
    const { x, y, z } = layout;
    world.style.transform =
      "translate(" + x + "px," + y + "px) scale(" + z + ")";
    $("center").textContent = Math.round(z * 100) + "%";
    board.style.backgroundPosition = x + "px " + y + "px";
  }
  function fit() {
    if (!m || !board.clientWidth) return;
    if (m.system) {
      fitSystem(m, layout, board.clientWidth, board.clientHeight);
      transform();
      return;
    }
    if (layout.drawing) {
      const { width, height } = layout.drawing;
      layout.z = Math.max(
        0.65,
        Math.min(
          1.2,
          (board.clientWidth - 15) / width,
          (board.clientHeight - 44) / height,
        ),
      );
      layout.x = Math.max(0, (board.clientWidth - width * layout.z) / 2);
      layout.y = Math.max(0, (board.clientHeight - 35 - height * layout.z) / 2);
      transform();
      return;
    }
    const xs = m.states.map(
        (k) => required(layout.points.get(k), "layout.points.get(k)").x,
      ),
      ys = m.states.map(
        (k) => required(layout.points.get(k), "layout.points.get(k)").y,
      );
    const w = board.clientWidth,
      h = board.clientHeight;
    const loop = m.edges.some((e) => e.from === e.to);
    const z = Math.min(
      1.22,
      (w - 32) / (Math.max(...xs) - Math.min(...xs) + 275),
      (h - 52) / (Math.max(...ys) - Math.min(...ys) + (loop ? 219 : 122)),
    );
    layout.z = Math.max(0.08, z);
    layout.x = w / 2 - (z * (Math.min(...xs) + Math.max(...xs))) / 2;
    layout.y =
      (h - 33) / 2 -
      (z * (Math.min(...ys) + Math.max(...ys) - (loop ? 80 : 0))) / 2;
    transform();
  }
  new ResizeObserver(fit).observe(board);
  $("center").onclick = fit;
  $("arrange").onclick = () => {
    arrange();
    fit();
    paint();
  };
  function zoom(
    k: number,
    x: number = board.clientWidth / 2,
    y: number = board.clientHeight / 2,
  ) {
    const z = Math.max(0.08, Math.min(2.4, layout.z * k));
    layout.x = x + ((layout.x - x) * z) / layout.z;
    layout.y = y + ((layout.y - y) * z) / layout.z;
    layout.z = z;
    transform();
  }
  $("grow").onclick = () => {
    zoom(1.2);
  };
  $("shrink").onclick = () => {
    zoom(1 / 1.2);
  };
  board.onwheel = (e) => {
    if (!m || (!e.ctrlKey && !e.metaKey)) return;
    e.preventDefault();
    const r = board.getBoundingClientRect();
    zoom(e.deltaY > 0 ? 0.9 : 1.1, e.clientX - r.left, e.clientY - r.top);
  };
  function point(e: MouseEvent) {
    const r = board.getBoundingClientRect();
    return {
      x: (e.clientX - r.left - layout.x) / layout.z,
      y: (e.clientY - r.top - layout.y) / layout.z,
    };
  }
  // Keep the active label inside the viewport as its card grows.
  world.addEventListener("input", (e) => {
    if (!(e.target instanceof Element)) return;

    const box = e.target.closest<HTMLElement>(".stateCard,.edgeLabel");
    if (
      !box ||
      !(e.target instanceof HTMLElement && e.target.isContentEditable)
    )
      return;
    const width = box.getBoundingClientRect().width;
    if (width > board.clientWidth - 24) zoom((board.clientWidth - 24) / width);
    const bounds = board.getBoundingClientRect(),
      rect = box.getBoundingClientRect();
    const dx =
      Math.max(0, bounds.left + 8 - rect.left) +
      Math.min(0, bounds.right - 8 - rect.right);
    if (dx) {
      layout.x += dx;
      transform();
    }
  });
  function attachLabels(container: HTMLElement) {
    for (const label of container.querySelectorAll<HTMLElement>(
      "[data-rename]",
    )) {
      const button = label.closest("button");
      if (button)
        bindDeclaration(
          button,
          label,
          +required(label.dataset.rename, "label.dataset.rename"),
          getEditor(),
        );
    }
  }
  function paint() {
    const strip = $("declarations");
    const scroll = strip.scrollLeft;
    strip.replaceChildren();
    const icons = {
      type: "Shapes",
      var: "Variable",
      const: "Variable",
      def: "CodeXml",
      expect: "Flag",
      action: "Zap",
      state: "Circle",
    };
    function addLabel(kind: string, name: string, line: number, col?: number) {
      const button = document.createElement("button");
      button.dataset.kind = kind;
      button.innerHTML =
        icon(hasKey(icons, kind) ? icons[kind] : "CodeXml") +
        "<span>" +
        esc(name) +
        "</span>";
      const label = required(button.querySelector("span"), "span");
      label.dataset.rename = String(line);
      if (col != null) label.dataset.column = String(col);
      button.title = atIndex(doc.clean, line);
      button.onclick = (e) => {
        if (e.detail > 1) return;
        const editor = getEditor();
        const span = sourceSpan(editor, { line });
        if (col != null) {
          span.from += col;
          span.to = span.from + name.length;
          span.precise = true;
        }
        editor.highlight(span, true);
      };
      strip.append(button);
    }
    for (const line of doc.top) {
      const match = atIndex(doc.clean, line).match(
        /^(var|action|type|const|def)\s+(\w+)/,
      );
      const title = propertyName(atIndex(doc.clean, line));
      if (title != null) addLabel("expect", title, line);
      if (!match) continue;
      if (
        atIndex(match, 1) === "action" &&
        !m?.system &&
        m?.edges.some((e) => e.line === line)
      )
        continue;
      addLabel(atIndex(match, 1), atIndex(match, 2), line);
      if (
        atIndex(match, 1) === "type" &&
        line !== (m?.system ? undefined : m?.decl)
      )
        for (const v of doc.variants.get(line) ?? [])
          addLabel("state", v.name, v.line, v.col);
    }
    attachLabels(strip);
    strip.scrollLeft = scroll;
    const info = layoutState(file);
    if (info.styling) {
      panel($("appearance"), doc, getEditor(), icon, info, groupModel);
      return;
    }
    if (info.expr) {
      $("hint").textContent =
        "Click to reveal source · Double-click to edit · + to combine";
      expr.sync(file, info.targetLine);
      delete info.targetLine;
      return;
    }
    if (root.classList.contains("flowing")) {
      $("hint").textContent =
        "Click to reveal source · Double-click to edit · Drag the grip to move";
      showFlow(doc, system, layoutState(file), forms);
      return;
    }
    $("newRule").disabled = !m;
    $("dock").hidden = !m;
    $("empty").hidden = !!m;
    world.replaceChildren();
    if (m?.system && !m.nodes.length) {
      $("empty").hidden = false;
      $("dock").hidden = true;
      $("empty").innerHTML =
        icon("Box") +
        '<b>Build a system</b><small>Add actors and channels. Connect them to send and receive messages.</small><button class="primary" id="startActor">Add first actor</button>';
      $("startActor").onclick = () => {
        forms.actor();
      };
      $("hint").textContent =
        "Each actor can own local variables, actions and a process.";
      return;
    }
    if (!m) {
      $("empty").innerHTML =
        icon("Workflow") +
        '<b>Build a state machine</b><small>Start with a state, then connect it to the next one. Existing code stays in place.</small><button class="primary" id="startState">Add first state</button>';
      $("startState").onclick = () => {
        stateForm();
      };
      $("hint").textContent = "The builder uses top-level enum variables.";
      return;
    }
    const hint = $("hint");
    hint.innerHTML = connecting
      ? "<span>Choose a destination for " +
        esc(connecting) +
        '</span><button id="cancelLink">Cancel</button>'
      : "<span>Double-click a name to rename · Enter for details · Drag a dot to connect</span>";
    if (connecting)
      $("cancelLink").onclick = () => {
        connecting = null;
        paint();
      };
    if (m.system) {
      if (!connecting)
        hint.textContent =
          "Double-click a name to rename · Enter for details · Drag a dot to connect";
      world.innerHTML = drawSystem(m, layout, connecting, {
        esc,
        icon,
        colors,
      });
      attachLabels(world);
      problems();
      return;
    }
    const visibleMachine = m;
    const omitted = doc.actions.filter(
      (a) => !visibleMachine.edges.some((e) => e.line === a.line),
    );
    if (omitted.length && !connecting) {
      hint.innerHTML +=
        '<button id="omitted">' + omitted.length + " in code</button>";
      $("omitted").onclick = () => {
        modal(
          "Other actions",
          "<small>These actions use another variable or more complex logic. Edit them in the source.</small>" +
            omitted
              .map(
                (a) => "<p>" + esc(a.name) + " · Line " + (a.line + 1) + "</p>",
              )
              .join(""),
        );
      };
    }
    const { decl, initial } = m;
    const paths = [],
      labels = [];
    const count = new Map<string, number>();
    for (const [i, e] of m.edges.entries()) {
      const a = required(
          layout.points.get(e.from),
          "layout.points.get(e.from)",
        ),
        b = required(layout.points.get(e.to), "layout.points.get(e.to)");
      const key = e.from + " " + e.to,
        ra = cardWidth(e.from) / 2,
        rb = cardWidth(e.to) / 2,
        idx = count.get(key) || 0;
      count.set(key, idx + 1);
      const side = b.x >= a.x ? 1 : -1;
      let x = (a.x + b.x) / 2,
        y = (a.y + b.y) / 2,
        d;
      if (e.from === e.to) {
        const height = 86 + idx * 40;
        d = `M${a.x + ra} ${a.y} c85 0 75 -${height} -${ra} -${height} s-${ra + 85} ${height} -${ra + 3} ${height}`;
        y -= height;
      } else if (Math.abs(a.x - b.x) < ra + rb + 8) {
        const s = b.y > a.y ? 1 : -1;
        x += s * (132 + idx * 73);
        d = `M${a.x + ra * s} ${a.y} Q${x} ${a.y} ${x} ${y} T${b.x + (rb + 6) * s} ${b.y}`;
      } else {
        const diagonal = Math.abs(a.y - b.y) > 80;
        const dir = diagonal && a.y > b.y ? -side : side;
        const start = a.x + ra * dir,
          end = b.x + (diagonal ? 1 : -1) * dir * (rb + 9);
        const bend =
          idx * 54 +
          (m.edges.some((o) => o.from === e.to && o.to === e.from) ? 34 : 0);
        x = diagonal
          ? (dir > 0 ? Math.max(start, end) : Math.min(start, end)) +
            dir * (25 + bend)
          : x;
        y -= diagonal ? 0 : side * bend;
        d = diagonal
          ? `M${start} ${a.y} C${x} ${a.y} ${x} ${a.y} ${x} ${y} S${x} ${b.y} ${end} ${b.y}`
          : `M${start} ${a.y} Q${start + side * 30} ${y} ${x} ${y} T${end} ${b.y}`;
      }
      if (layout.drawing) {
        const route = atIndex(layout.drawing.edges, i);
        x = route.x;
        y = route.y;
        d = routePath(route.points);
      }
      const ink = colors.edge(e.name);
      paths.push(
        `<path class="link" style="stroke:${ink || "var(--edge)"}" d="${d}" marker-end="url(#tip)"/><path data-edge="${i}" class="hit" d="${d}"/>`,
      );
      labels.push(
        `<button data-edge="${i}" class="edgeLabel" style="color:${ink || "var(--text)"};left:${x}px;top:${y}px" title="${esc(e.name + " · " + e.from + " → " + e.to + (e.guard ? " when " + e.guard : ""))}">${icon("Zap")}<span data-rename="${e.line}">${esc(e.name)}</span>${e.guard ? " +" : ""}</button>`,
      );
    }
    world.innerHTML =
      `<svg id="links"><defs><marker id="tip" viewBox="0 0 10 10" refX="9" refY="5" markerWidth="6" markerHeight="6" orient="auto"><path d="M0 0L10 5L0 10Z"/></marker></defs>${paths.join("")}<path id="wire"/></svg>` +
      labels.join("") +
      m.states
        .map((name, i) => {
          const p = required(
            layout.points.get(name),
            "layout.points.get(name)",
          );
          const color = cardColor(name);
          return `<div class="stateCard ${connecting === name ? "armed" : ""}" style="width:${cardWidth(name)}px;color:${color};left:${p.x}px;top:${p.y}px" data-key="${name}">
        <button class="stateBody" title="Edit ${name}"><span><i></i><span data-rename="${decl}" data-column="${atIndex(required(doc.variants.get(decl), "doc.variants.get(decl)"), i).col}">${esc(name)}</span></span><small>${initial === name ? icon("Play") + " Initial state" : esc(visibleMachine.name + " = " + name)}</small></button>
        <button class="port left" title="Connect from ${name}"></button><button class="port right" title="Connect from ${name}"></button>
        </div>`;
        })
        .join("");
    attachLabels(world);
    problems();
  }

  function problems() {
    const editor = getEditor(),
      info = layoutState(file);
    if (info.styling) return;
    if (info.expr) {
      expr.markIssues();
      return;
    }
    if (info.flow) {
      markFlow($("flow"), editor, icon);
      return;
    }
    world.querySelectorAll<HTMLElement>(".issueBadge").forEach((el) => {
      el.remove();
    });
    if (!m || !editor.issues.length) return;
    const groups = new Map<
      HTMLElement,
      Set<import("./diagnostics.ts").Issue>
    >();
    for (const { el, span } of boardTargets(world, m, editor)) {
      for (const d of editor.issues) {
        if (d.from < span.from || d.from > span.to) continue;
        if (!groups.has(el)) groups.set(el, new Set());
        required(groups.get(el), "groups.get(el)").add(d);
      }
    }
    for (const [el, set] of groups) badge(el, [...set], editor, icon);
  }

  function machineAt(v: Machine, line: number) {
    return (
      v.decl === line ||
      v.line === line ||
      v.edges.some((e) => line >= e.line && line <= (e.body.at(-1) ?? e.line))
    );
  }

  function route(pos: number, request: number, fallback: Span | null) {
    const info = layoutState(file),
      editor = getEditor();
    const line = editor.state.doc.lineAt(pos).number - 1;
    const visible = $("preview").classList.contains("building");
    const contains = (n: { line: number; end: number } | undefined) =>
      n && n.line <= line && line < n.end;
    const clear = () => {
      selectVisual(editor, null, fallback, true);
    };
    if (!doc.clean[line]) {
      clear();
      return;
    }

    function open(mode: string, name?: string) {
      const current = info.styling
        ? "style"
        : info.expr
          ? "expr"
          : info.flow
            ? "flow"
            : m?.system
              ? "system"
              : "states";
      info.styling = mode === "style";
      info.expr = mode === "expr";
      info.flow = mode === "flow";
      if (mode === "system" || mode === "states")
        info.system = mode === "system";
      if (mode === "states") {
        if (name === undefined) delete info.name;
        else info.name = name;
      }
      if (!visible) showBuilder();
      else if (mode !== current || (mode === "states" && name !== m?.name))
        sync(file);
      follow(pos);
    }

    const view = appearance(doc);
    if (
      line === view.start ||
      view.rules.some((r) => line >= r.line && line < r.end)
    ) {
      const rule = view.rules.find((r) => line >= r.line && line < r.end);
      if (rule?.kind === "positions") {
        showPositions(rule.target);
        return;
      }
      if (rule) info[`${rule.kind}Target`] = rule.target;
      if (info.styling && visible) sync(file);
      open("style");
      return;
    }
    const machine =
      doc.machines.find((v) => v.name === info.name && machineAt(v, line)) ??
      doc.machines.find((v) => machineAt(v, line));
    if (machine) {
      open("states", machine.name);
      return;
    }
    const node = system.nodes.find(contains);
    const member = node?.items?.find(contains);
    const type = system.channels.some((c) =>
      contains(system.types.get(c.type)),
    );
    const flow = contains(node?.kind === "actor" ? node.process : undefined);
    if (!doc.continuation.has(line)) {
      if (flow) {
        open("flow");
        return;
      }
      if (
        type ||
        node?.line === line ||
        (member?.line === line && member.kind !== "def") ||
        system.edges.some((e) => e.line === line)
      ) {
        open("system");
        return;
      }
    }

    // Use the parser's actual spans for expression lines. A late worker reply
    // must never take the user back to a previous click or document.
    expr.readRoots(file.source, (roots) => {
      if (
        request !== navigation ||
        dialog.open ||
        visible !== $("preview").classList.contains("building")
      )
        return;
      if (roots && expr.locate(pos, roots) >= 0) {
        open("expr");
        return;
      }
      if (flow) {
        open("flow");
        return;
      }
      if (node || type) {
        open("system");
        return;
      }
      if (fallback && !roots) {
        const head = doc.top.findLast((i) => i <= line);
        if (
          head != null &&
          /^(expect|def|var|const|done|scenario)\b/.test(
            atIndex(doc.clean, head),
          )
        ) {
          open("expr");
        }
      }
      clear();
    });
  }

  function follow(pos: number, clicked = false, fallback: Span | null = null) {
    const request = ++navigation;
    if (!navigationReady || dialog.open || drag || connecting) return;
    if (clicked) {
      route(pos, request, fallback);
      return;
    }
    if (!$("preview").classList.contains("building")) return;
    const info = layoutState(file),
      editor = getEditor();
    if (info.styling) {
      const line = editor.state.doc.lineAt(pos).number - 1;
      const rule = appearance(doc).rules.find(
        (r) => line >= r.line && line < r.end,
      );
      const el =
        rule &&
        $("appearance").querySelector<HTMLElement>(
          '[data-line="' + rule.line + '"]',
        );
      if (el) selectVisual(editor, el, sourceSpan(editor, rule), true);
      return;
    }
    if (info.expr) {
      expr.follow(pos);
      return;
    }
    const line = editor.state.doc.lineAt(pos).number - 1;
    const contains = (n: { line: number; end: number } | undefined) =>
      n && n.line <= line && line < n.end;
    if (info.flow) {
      const owner = system.actors.find((a) => contains(a.process));
      if (owner && owner.name !== info.owner) {
        info.owner = owner.name;
        showFlow(doc, system, info, forms);
      }
      const block = Array.from<HTMLElement>(
        $("flow").querySelectorAll<HTMLElement>(".flowNode"),
      )
        .reverse()
        .find((el) =>
          contains({
            line: +required(el.dataset.line, "el.dataset.line"),
            end: +required(el.dataset.end, "el.dataset.end"),
          }),
        );
      if (block) {
        selectVisual(
          editor,
          block.querySelector<HTMLElement>(".flowRow"),
          sourceSpan(editor, {
            line: +required(block.dataset.line, "block.dataset.line"),
            end: +required(block.dataset.end, "block.dataset.end"),
          }),
          true,
        );
        return;
      }
      if (owner) {
        $("flow").scrollTop = 0;
        selectVisual(
          editor,
          $("owner"),
          sourceSpan(editor, required(owner.process, "owner.process")),
          true,
        );
        return;
      }
    } else if (m) {
      if (!m.system) {
        const matches = (v: Machine) => machineAt(v, line);
        const next = doc.machines.find(matches);
        if (!matches(m) && next) {
          info.name = next.name;
          sync(file);
        }
      }
      const targets = boardTargets(world, m, editor);
      let hit: (typeof targets)[number] | undefined = targets
        .filter(({ span: s }) => pos >= s.from && pos <= s.to)
        .sort((a, b) => a.span.to - a.span.from - (b.span.to - b.span.from))[0];
      if (!hit && !m.system && line === m.decl)
        hit = targets.find((t) => t.span.precise);
      if (hit) {
        selectVisual(editor, hit.el, hit.span, true);
        panToNode(board, hit.el, layout, transform);
        return;
      }
    }
    selectVisual(editor, null, null, true);
  }
  let lastClick: { el: Element; time: number } | null;
  function preview(
    el: HTMLElement | null | undefined,
    hit: EventTarget | null,
  ) {
    if (!el || !m) return false;
    const editor = getEditor();
    const target = boardTargets(world, m, editor).find((t) => t.el === el);
    if (!target) return false;
    const now = performance.now();
    const edit = lastClick?.el === el && now - lastClick.time < 500;
    lastClick = edit ? null : { el, time: now };
    if (edit && hit instanceof Element && !hit.closest("svg,small,em")) {
      const label = hit
        .closest("button")
        ?.querySelector<HTMLElement>("[data-rename]");
      if (label) {
        editDeclaration(
          label,
          +required(label.dataset.rename, "label.dataset.rename"),
          editor,
        );
        return true;
      }
    }
    if (!edit) selectVisual(editor, el, target.span);
    return !edit;
  }

  function begin(e: PointerEvent, kind: string, name?: string) {
    if (e.button !== 0) return;
    e.preventDefault();
    drag = {
      kind,
      name,
      x: e.clientX,
      y: e.clientY,
      id: e.pointerId,
      start: m ? point(e) : null,
      origin: {
        ...(name
          ? required(layout.points.get(name), "layout.points.get(name)")
          : layout),
      },
    };
    root.setPointerCapture(e.pointerId);
  }
  $("newState").onpointerdown = (e) => {
    begin(e, "add");
  };
  $("newState").onclick = (e) => {
    if (!e.detail) stateForm();
  };
  for (const kind of ["actor", "channel"] as const) {
    const button = $(kind === "actor" ? "addActor" : "addChannel");
    button.onpointerdown = (e) => {
      begin(e, kind);
    };
    button.onclick = (e) => {
      if (!e.detail) forms[kind]();
    };
  }
  const memberSelector = "[data-member],[data-step],[data-add],[data-type]";
  function reorder(movingStep: HTMLElement, row: HTMLElement) {
    const owner = system.node(
      required(
        required(row.parentElement, "row.parentElement").dataset.key,
        "row.parentElement.dataset.key",
      ),
    );
    if (owner?.kind !== "actor" || !owner.process?.steps) return;
    const steps = owner.process.steps;
    const from = +required(movingStep.dataset.step, "movingStep.dataset.step"),
      to = +required(row.dataset.step, "row.dataset.step");
    const lines = doc.lines.slice();
    const step = atIndex(steps, from);
    const block = lines.splice(step.line, step.end - step.line);
    lines.splice(
      from < to
        ? atIndex(steps, to).end - block.length
        : atIndex(steps, to).line,
      0,
      ...block,
    );

    apply(lines.join("\n"));
  }
  board.onpointerdown = (e) => {
    if (!(e.target instanceof Element)) return;

    const step = e.target.closest<HTMLElement>(".procStep[data-sort=true]");
    if (step && !connecting) {
      begin(e, "step");
      if (drag) drag.step = step;
      return;
    }
    if (
      !m ||
      e.target.closest<HTMLElement>("#dock,[data-edge],#empty") ||
      (!connecting && e.target.closest<HTMLElement>(memberSelector))
    )
      return;
    const name = e.target.closest<HTMLElement>("[data-key]")?.dataset.key;
    begin(
      e,
      !name
        ? "pan"
        : e.target.closest<HTMLElement>(".port")
          ? "connect"
          : "move",
      name,
    );
  };
  board.onclick = (e) => {
    if (!(e.target instanceof Element)) return;

    const member = e.target.closest<HTMLElement>(memberSelector);
    if (
      member &&
      e.detail &&
      !member.hasAttribute("data-add") &&
      preview(member, e.target)
    )
      return;
    if (member && m?.system) {
      forms.member(
        required(
          m.node(
            required(
              required(
                member.closest<HTMLElement>("[data-key]"),
                'member.closest<HTMLElement>("[data-key]")',
              ).dataset.key,
              "builder.ts value",
            ),
          ),
          "builder.ts value",
        ),
        member,
      );
      return;
    }
    const link = e.target.closest<HTMLElement>("[data-edge]");
    if (link) {
      if (
        e.detail &&
        preview(
          world.querySelector<HTMLElement>(
            '.edgeLabel[data-edge="' +
              required(link.dataset.edge, "edge index") +
              '"]',
          ),
          e.target,
        )
      )
        return;
      const edge = m?.edges[Number(link.dataset.edge)];
      if (!edge) return;
      transition(edge.from, edge.to, edge);
    } else if (!e.detail && e.target.closest<HTMLElement>("[data-key]")) {
      const name = required(
        required(
          e.target.closest<HTMLElement>("[data-key]"),
          '(e.target).closest<HTMLElement>("[data-key]")',
        ).dataset.key,
        "builder.ts value",
      );
      if (connecting) transition(connecting, name);
      else if (e.target.closest<HTMLElement>(".port")) {
        connecting = name;
        paint();
      } else stateForm(name);
    }
  };
  root.onpointermove = (e) => {
    if (!drag || e.pointerId !== drag.id) return;
    const dx = e.clientX - drag.x,
      dy = e.clientY - drag.y;
    if (!drag.moved && Math.hypot(dx, dy) < 4) return;
    drag.moved = true;
    const { origin, kind, name } = drag;
    if (kind === "step" && drag.step) {
      const dragged = drag.step;
      const target = document
        .elementFromPoint(e.clientX, e.clientY)
        ?.closest<HTMLElement>(".procStep[data-sort=true]");
      world
        .querySelectorAll<HTMLElement>(".procStep")
        .forEach((row) =>
          row.classList.toggle(
            "stepTarget",
            row === target &&
              row.parentNode === dragged.parentNode &&
              row !== dragged,
          ),
        );
      return;
    }
    if (["add", "actor", "channel", "process"].includes(kind)) {
      if (!document.getElementById("ghost"))
        root.insertAdjacentHTML(
          "beforeend",
          '<div id="ghost">+ ' + (kind === "add" ? "State" : kind) + "</div>",
        );
      Object.assign($("ghost").style, {
        left: e.clientX + "px",
        top: e.clientY + "px",
      });
    } else if (kind === "pan") {
      layout.x = origin.x + dx;
      layout.y = origin.y + dy;
      transform();
    } else if (kind === "move" && name) {
      delete layout.drawing;
      layout.points.set(name, {
        x: origin.x + dx / layout.z,
        y: origin.y + dy / layout.z,
      });
      paint();
    } else {
      const end = point(e),
        start = required(drag.start, "drag.start");
      $("wire").setAttribute("d", `M${start.x} ${start.y} L${end.x} ${end.y}`);
      const target = document
        .elementFromPoint(e.clientX, e.clientY)
        ?.closest<HTMLElement>("[data-key]");
      world
        .querySelectorAll<HTMLElement>(".stateCard")
        .forEach((el) => el.classList.toggle("armed", el === target));
    }
  };
  root.onpointercancel = () => {
    drag = null;
    document.getElementById("ghost")?.remove();
    paint();
  };
  root.onpointerup = (e) => {
    if (!drag || e.pointerId !== drag.id) return;
    const { kind, name, moved, step } = drag;
    drag = null;
    document.getElementById("ghost")?.remove();
    const target = document.elementFromPoint(e.clientX, e.clientY);
    const to = target?.closest<HTMLElement>("[data-key]")?.dataset.key;
    if (kind === "process") {
      if (!moved) {
        forms.addProcess();
        return;
      }
      const actor = to && system.node(to);
      if (actor && actor.kind === "actor") forms.process(actor);
      else toast("Drop the process on an actor");
      return;
    }
    if (kind === "step" && step) {
      const row = target?.closest<HTMLElement>(".procStep[data-sort=true]");
      world.querySelectorAll<HTMLElement>(".stepTarget").forEach((r) => {
        r.classList.remove("stepTarget");
      });
      if (!moved) {
        if (!preview(step, target))
          forms.member(
            required(
              system.node(
                required(
                  required(step.parentElement, "step.parentElement").dataset
                    .key,
                  "step.parentElement.dataset.key",
                ),
              ),
              "system.node(step.parentElement.dataset.key)",
            ),
            step,
          );
      } else if (row && row !== step && row.parentNode === step.parentNode)
        reorder(step, row);
      return;
    }
    if (["add", "actor", "channel", "process"].includes(kind)) {
      if (!moved || board.contains(target))
        if (kind === "add")
          stateForm(undefined, moved && m ? point(e) : undefined);
        else
          forms[kind === "actor" ? "actor" : "channel"](
            undefined,
            moved ? point(e) : undefined,
          );
    } else if (kind === "connect" && moved && name) {
      if (to) transition(name, to);
      else {
        paint();
        toast(
          m?.system
            ? "Drop on an actor or channel"
            : "Drop the connection on a state",
        );
      }
    } else if (!moved) {
      if (!name) {
        connecting = null;
        selectVisual(getEditor(), null, null);
        paint();
      } else if (connecting) transition(connecting, name);
      else if (kind === "connect") {
        connecting = name;
        paint();
      } else if (!preview(target?.closest<HTMLElement>("[data-key]"), target))
        stateForm(name);
    }
  };
  const snapshots = new WeakMap<T.Draft, T.BuilderState>();
  function save(target: T.Draft) {
    const view = layouts.get(target);
    if (view) snapshots.set(target, structuredClone(view));
  }
  function restore(target: T.Draft) {
    if (snapshots.has(target))
      layouts.set(
        target,
        structuredClone(
          required(snapshots.get(target), "snapshots.get(target)"),
        ),
      );
    else layouts.delete(target);
    sync(target);
    fit();
  }
  function cardColor(name: string) {
    if (!m) return "var(--accent)";
    const variable = m.name;
    const matches = reachable?.states.filter(
      (s) => s.globals?.[variable]?.v === name,
    );
    if (
      matches?.length &&
      matches.every((s) => s.colour === atIndex(matches, 0).colour) &&
      ink(atIndex(matches, 0).colour)
    )
      return ink(atIndex(matches, 0).colour);
    return colors.field(m.name, name) || "var(--accent)";
  }
  function checked(model: T.Model) {
    const next = { actors: model.actors, globals: model.globals };
    const changed = JSON.stringify(groupModel) !== JSON.stringify(next);
    groupModel = next;
    if (
      changed &&
      layoutState(file).styling &&
      !document.getElementById("groupRules")?.contains(document.activeElement)
    )
      paint();
    reachable = {
      source: file.source,
      states: model.check.graph?.states ?? [],
    };
    if (!m || m.system) return;
    for (const card of world.querySelectorAll<HTMLElement>(
      ".stateCard:not(.systemCard)",
    ))
      card.style.color = cardColor(
        required(card.dataset.key, "card.dataset.key"),
      );
  }
  return { sync, save, restore, follow, openExpressions, problems, checked };
}
