import { atIndex, formValue, required } from "./guards.ts";
import type * as T from "./types.ts";
import type { Channel } from "./system-model.ts";
import type { Actor, ActorMember } from "./system-model.ts";
import type { Point } from "./position-rules.ts";
import { renamePlan } from "./rename.ts";
import { insertBlock, replaceName } from "./machine.ts";

export function systemForms({
  openExpressions,
  openFlow,
  $,
  esc,
  icon,
  modal,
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
  source,
}: T.Forms) {
  const val = (id: string) => formValue($(id));
  const check = (label: string, id: string, on: boolean) =>
    '<label class="check"><input type="checkbox" id="' +
    id +
    '" ' +
    (on ? "checked" : "") +
    ">" +
    esc(label) +
    "</label>";
  const area = (label: string, value: string) =>
    "<label>" +
    esc(label) +
    '<textarea id="statements" spellcheck="false" required>' +
    esc(value) +
    "</textarea></label>";
  function form(
    title: string,
    fields: string,
    submit: () => void,
    remove?: (() => void) | null,
  ) {
    modal(
      title,
      '<div class="fields">' + fields + buttons(title, !!remove) + "</div>",
      submit,
    );
    if (remove)
      $("remove").onclick = () => {
        if ($("remove").dataset.confirm) remove();
        else {
          $("remove").dataset.confirm = "1";
          $("remove").textContent = "Confirm delete";
        }
      };
    const first = $("content").querySelector<
      HTMLInputElement | HTMLTextAreaElement
    >("input:not([type=checkbox]),textarea");
    first?.focus();
    first?.select();
  }
  function patch(start: number, end: number, rows: string[], rename?: string) {
    let lines = source().doc.lines.slice();
    if (rename) {
      const plan = renamePlan(source().doc, start);
      if (plan.name !== rename) {
        if ("blocked" in plan) {
          error(plan.blocked);
          return;
        }
        if (plan.error(rename)) {
          error(plan.error(rename));
          return;
        }
        lines = plan.render(rename).split("\n");
      }
    }
    lines.splice(start, end - start, ...rows);
    apply(lines.join("\n"));
  }
  function lineAt(i: number, text: string) {
    const { doc } = source();
    return (
      required(
        atIndex(doc.lines, i).match(/^\s*/),
        "doc.lines[i].match(/^\\s*/)",
      )[0] +
      text +
      atIndex(doc.lines, i).slice(atIndex(doc.clean, i).length)
    );
  }
  function replaceNode(
    n: Actor | Channel | ActorMember,
    name: string,
    text: string,
  ) {
    const plan = renamePlan(source().doc, n.line);
    if ("blocked" in plan) {
      error(plan.blocked);
      return;
    }
    if (plan.error(name)) {
      error(plan.error(name));
      return;
    }
    const lines = plan.render(name).split("\n");
    lines[n.line] = lineAt(n.line, text);
    apply(lines.join("\n"));
  }
  function deleteNode(n: Actor | Channel) {
    const refs = source().doc.lines.flatMap((line, i) =>
      (i < n.line || i >= n.end) && replaceName(line, n.name, "") !== line
        ? [i + 1]
        : [],
    );
    if (refs.length) {
      error("Remove references on lines " + refs.join(", ") + " first.");
      return;
    }
    patch(n.line, n.end, []);
  }
  function addNode(
    text: string,
    name: string,
    point: Point | undefined,
    declaration: boolean,
  ) {
    const { doc, layout } = source();
    if (point) layout.points.set(name, point);
    apply(insertBlock(doc, text, declaration));
  }
  const renameNote =
    "<small>Renaming updates matching identifiers throughout the specification.</small>";
  function actor(n?: Actor, point?: Point) {
    const params = n?.params || "";
    const match = params.match(/^(count|pool|in)\s+(\S+)(.*)$/);
    const kind = match?.[1] || "single";
    form(
      n ? "Edit actor" : "Add actor",
      field("Actor name", "actorName", n?.name || unique("Worker")) +
        '<div class="pair">' +
        drop(
          "Instances",
          "instances",
          ["single", "count", "pool", "in"],
          kind,
        ) +
        field("Size or set", "copies", match?.[2] || "2", "") +
        "</div>" +
        (n
          ? renameNote
          : check(
              "Start with active = false (otherwise a process)",
              "localFlag",
              true,
            )),
      () => {
        const name = val("actorName"),
          mode = val("instances"),
          size = val("copies");
        if (!valid(name) || (name !== n?.name && used(name))) {
          error("Choose an unused actor identifier.");
          return;
        }
        if (mode !== "single" && !size) {
          error("Enter a count or set.");
          return;
        }
        const extra = match?.[3] ?? params;
        const head =
          "actor " +
          name +
          (mode === "single" ? "" : " " + mode + " " + size) +
          (extra ? " " + extra.trim() : "") +
          ":";
        if (n) replaceNode(n, name, head);
        else
          addNode(
            head +
              ($("localFlag").checked
                ? "\n    var active: bool = false"
                : "\n    process:\n        assert true"),
            name,
            point,
            false,
          );
      },
      n &&
        (() => {
          deleteNode(n);
        }),
    );
    const toggle = () => ($("copies").disabled = val("instances") === "single");
    $("instances").onchange = toggle;
    toggle();
  }
  function channel(n?: Channel, point?: Point) {
    const { m } = source();
    const type = n?.type || m.channels[0]?.type || "Msg";
    const flags = ["lossy", "reorder", "duplicate", "drop when full"];
    const owners = [
      ...new Set([
        "Shared",
        ...m.actors.map((a) => a.name),
        ...(n?.per ? [n.per] : []),
      ]),
    ];
    form(
      n ? "Edit channel" : "Add channel",
      field("Channel name", "channelName", n?.name || unique("net")) +
        '<div class="pair">' +
        field("Message type", "messageType", type, 'list="msgTypes" required') +
        field("Capacity", "capacity", n?.capacity || "2") +
        "</div>" +
        '<datalist id="msgTypes">' +
        Array.from(
          m.types.keys(),
          (t) => "<option>" + esc(t) + "</option>",
        ).join("") +
        "</datalist>" +
        '<div id="newType">' +
        field("New message variants", "variants", "Ping | Pong", "") +
        "</div>" +
        drop("Queue per actor", "owner", owners, n?.per || "Shared") +
        '<div class="flags">' +
        flags
          .map((f, i) => check(f, "flag" + i, !!n?.options.includes(f)))
          .join("") +
        "</div>" +
        (n ? renameNote : ""),
      () => {
        const name = val("channelName"),
          type = val("messageType"),
          capacity = val("capacity"),
          owner = val("owner");
        if (
          !valid(name) ||
          (name !== n?.name && used(name)) ||
          !valid(type) ||
          name === type
        ) {
          error("Choose distinct channel and message type names.");
          return;
        }
        const create = !m.types.has(type);
        if (create && !val("variants")) {
          error("Define at least one message variant.");
          return;
        }
        const options = [
          ...flags.filter((f, i) => $(`flag${i}`).checked),
          ...(n?.options || []).filter((f) => !flags.includes(f)),
        ];
        const head =
          "channel " +
          name +
          (owner === "Shared" ? "" : " per " + owner) +
          ": " +
          type +
          " max " +
          capacity +
          (options.length ? " (" + options.join(", ") + ")" : "");
        const declaration = create
          ? "type " + type + " = " + val("variants") + "\n\n"
          : "";
        if (n) replaceNode(n, name, declaration + head);
        else addNode(declaration + head, name, point, true);
      },
      n &&
        (() => {
          deleteNode(n);
        }),
    );
    const toggle = () =>
      ($("newType").hidden = m.types.has(val("messageType")));
    $("messageType").oninput = toggle;
    toggle();
  }
  function messageType(n: Channel) {
    const t = source().m.types.get(n.type);
    if (!t || t.end !== t.line + 1) {
      getEditor().jump((t?.line ?? n.line) + 1);
      return;
    }
    form(
      "Edit message type",
      field("Variants of " + n.type, "variants", t.body) +
        "<small>Shared by all channels using this type.</small>",
      () => {
        patch(t.line, t.end, [
          lineAt(t.line, "type " + n.type + " = " + val("variants")),
        ]);
      },
    );
  }
  function linesFor(text: string, prefix: string) {
    return text
      .trimEnd()
      .split("\n")
      .map((s) => (s ? prefix + s : ""));
  }
  function body(start: number, end: number, prefix: string) {
    return source()
      .doc.lines.slice(start, end)
      .map((s) => (s.startsWith(prefix) ? s.slice(prefix.length) : s))
      .join("\n");
  }
  function chooser(a: Actor) {
    const kinds = ["Variable", "Action", a.process ? "Step" : "Process"];
    modal(
      "Add to " + a.name,
      kinds
        .map(
          (kind, i) =>
            '<button type="button" data-kind="' +
            i +
            '">' +
            icon(["Variable", "Zap", "Workflow"][i] ?? "CodeXml") +
            " " +
            kind +
            "</button>",
        )
        .join(""),
    );
    $("content")
      .querySelectorAll("button")
      .forEach(
        (b, i) => (b.onclick = () => [variable, action, process][i]?.(a)),
      );
  }
  function variable(a: Actor, item?: ActorMember) {
    const match = item?.head.match(/^var\s+(\w+)\s*:\s*(.+?)\s*=\s*(.+)$/);
    if (item && !match) {
      getEditor().jump(item.line + 1);
      return;
    }
    form(
      item ? "Edit variable" : "Add variable",
      field("Local name", "localName", match?.[1] || "count1") +
        field("Type", "localType", match?.[2] || "0..3") +
        field("Initial value", "initialValue", match?.[3] || "0"),
      () => {
        const name = val("localName");
        if (!valid(name)) {
          error("Enter a variable name.");
          return;
        }
        const text =
          "var " + name + ": " + val("localType") + " = " + val("initialValue");
        if (item) replaceNode(item, name, text);
        else patch(a.line + 1, a.line + 1, [a.indent + text]);
      },
      item &&
        (() => {
          patch(item.line, item.line + 1, []);
        }),
    );
  }
  function action(a: Actor, item?: ActorMember) {
    const prefix = a.indent.repeat(2);
    const head = item?.head.slice(0, -1) || "action " + unique("Update");
    form(
      item ? "Edit behavior" : "Add action",
      field("Action or handler header", "behavior", head) +
        area(
          "Statements",
          item ? body(item.line + 1, item.end, prefix) : "assert true",
        ),
      () => {
        const header = val("behavior").replace(/:$/, "") + ":";
        if (!/^(action|on)\s+/.test(header)) {
          error("Start the header with action or on.");
          return;
        }
        const rows = [
          item ? lineAt(item.line, header) : a.indent + header,
          ...linesFor($("statements").value, prefix),
        ];
        patch(
          item?.line ?? a.end,
          item?.end ?? a.end,
          rows,
          item?.kind === "action"
            ? header.match(/^action\s+(\w+)/)?.[1]
            : undefined,
        );
      },
      item &&
        (() => {
          patch(item.line, item.end, []);
        }),
    );
  }

  function process(a: Actor, step?: NonNullable<ActorMember["steps"]>[number]) {
    const p = a.process;
    if (p && !p.simple) {
      openFlow(a);
      return;
    }
    const steps = p?.steps || [];
    const first = !p || step === steps[0];
    const label = step?.label || unique("nextStep");
    const prefix = p?.indent || a.indent.repeat(2);
    const start = step?.line ?? p?.end ?? a.end,
      end = step?.end ?? start;
    const templates = new Map<string, string>();
    for (const c of source().m.channels) {
      const type = source().m.types.get(c.type);
      if (!type) continue;
      for (const variant of type.body.split("|")) {
        const name = variant.trim().replace(/\(\)$/, "");
        if (!valid(name)) continue;
        const ref =
          c.name +
          (c.per ? "[" + (c.per === a.name ? "me" : c.per + "[1]") + "]" : "");
        templates.set(
          "Send " + name + " → " + c.name,
          "send " + name + " on " + ref,
        );
        templates.set(
          "Receive " + name + " ← " + c.name,
          "receive " + name + " from " + ref,
        );
      }
    }
    for (const item of a.items) {
      const v = item.head.match(/^var\s+(\w+)\s*:\s*bool\b/);
      if (v)
        for (const b of ["true", "false"])
          templates.set(
            "Set " + atIndex(v, 1) + " to " + b,
            atIndex(v, 1) + " = " + b,
          );
    }
    form(
      step ? "Edit step" : p ? "Add step" : "Add process",
      "<small>" +
        esc(a.name) +
        " · " +
        (first ? "Entry step" : "Process step") +
        "</small>" +
        (!first ? field("Step label", "stepName", label) : "") +
        (templates.size
          ? drop(
              "Insert statement",
              "template",
              ["Choose an operation", ...templates.keys()],
              "Choose an operation",
            )
          : "") +
        area(
          "Statements",
          step ? body(step.start, step.end, prefix) : "assert true",
        ) +
        (!p ? check("Repeat as a loop", "loop", false) : "") +
        (!first
          ? "<small>Each step runs atomically. Use one statement per line.</small>"
          : ""),
      () => {
        const rows = [];
        let indent = prefix;
        if (!p) {
          rows.push(a.indent + "process:");
          if ($("loop").checked) {
            rows.push(prefix + "loop:");
            indent += "    ";
          }
        }
        if (!first) {
          const name = val("stepName");
          if (
            !valid(name) ||
            steps.some((s) => s !== step && s.label === name)
          ) {
            error("Choose a unique step identifier.");
            return;
          }
          rows.push(
            step ? lineAt(step.line, "then " + name) : prefix + "then " + name,
          );
        }
        if (!val("statements")) {
          error("Add a statement to this step.");
          return;
        }
        rows.push(...linesFor($("statements").value, indent));
        patch(start, end, rows, step && !first ? val("stepName") : undefined);
      },
      step && (!first || steps.length === 1)
        ? () => {
            patch(first ? required(p, "p").line : start, end, []);
          }
        : null,
    );
    if (document.getElementById("template"))
      $("template").onchange = () => {
        const statement = templates.get(val("template"));
        if (!statement) return;
        const box = $("statements");
        box.value =
          (!box.value || box.value === "assert true" ? "" : box.value + "\n") +
          statement;
        $("template").selectedIndex = 0;
      };
  }
  function rawProcess(a: Actor) {
    const p = a.process;
    if (!p) return;
    const prefix = a.indent.repeat(2);
    form(
      "Edit process",
      area("Process body", body(p.line + 1, p.end, prefix)) +
        "<small>Use then followed by a label to start a new atomic step.</small>",
      () => {
        patch(p.line + 1, p.end, linesFor($("statements").value, prefix));
      },
      () => {
        patch(p.line, p.end, []);
      },
    );
  }
  function addProcess() {
    const { actors } = source().m;
    if (!actors.length) {
      toast("Add an actor to own the process first.");
      return;
    }
    if (actors.length === 1) {
      process(atIndex(actors, 0));
      return;
    }
    modal(
      "Choose a process owner",
      actors
        .map(
          (a) =>
            '<button type="button">' +
            icon("Box") +
            esc(a.name) +
            " · " +
            (a.process ? "Add step" : "Add process") +
            "</button>",
        )
        .join(""),
    );
    $("content")
      .querySelectorAll("button")
      .forEach(
        (b, i) =>
          (b.onclick = () => {
            process(atIndex(actors, i));
          }),
      );
  }
  function connect(
    from: string,
    to: string,
    edge?: T.SystemModel["edges"][number],
  ) {
    const { m } = source();
    const f = m.node(from),
      t = m.node(to);
    if (!f || !t || f.kind === t.kind) {
      toast("Connect an actor to a channel, or a channel to an actor.");
      return;
    }
    const sending = f.kind === "actor";
    const a = f.kind === "actor" ? f : t,
      c = f.kind === "channel" ? f : t;
    if (a.kind !== "actor" || c.kind !== "channel") return;
    const type = m.types.get(c.type)?.body || "";
    const choices = type
      .split("|")
      .map((s) => atIndex(s.trim().split("("), 0).trim())
      .filter(Boolean);
    const p = a.process;
    const modes = [
      sending ? "Send action" : "Message handler",
      ...(p?.simple ? ["Append process step"] : []),
    ];
    const suffix = edge
      ? edge.suffix.replace(/:$/, "")
      : c.per
        ? "[" + (c.per === a.name ? "me" : c.per + "[1]") + "]"
        : "";
    const address = field("Channel reference", "address", c.name + suffix);
    const head =
      field(
        sending ? "Message" : "Message pattern",
        "message",
        edge?.message || choices[0] || "Ping",
        'list="messages" required',
      ) +
      '<datalist id="messages">' +
      choices.map((v) => "<option>" + esc(v) + "</option>").join("") +
      "</datalist>" +
      (type ? "<small>" + esc(type) + "</small>" : "") +
      address;
    const title = edge
      ? "Edit connection"
      : sending
        ? "Send message"
        : "Receive message";
    form(
      title,
      "<small>" +
        esc(from + " → " + to) +
        "</small>" +
        head +
        (edge
          ? ""
          : drop("Behavior", "mode", modes, atIndex(modes, 0)) +
            '<div id="sendName">' +
            field("Action name", "sendNameValue", unique("SendMessage"), "") +
            '</div><div id="handlerBody">' +
            area("Handler statements", "assert true") +
            "</div>"),
      () => {
        const message = val("message"),
          addr = val("address");
        if (!m.channels.some((ch) => ch.name === atIndex(addr.split("["), 0))) {
          error("Choose a declared channel.");
          return;
        }
        const make = (verb: string) =>
          verb +
          " " +
          message +
          (sending ? " on " : " from ") +
          addr +
          (verb === "on" ? ":" : "");
        if (edge) {
          patch(edge.line, edge.line + 1, [lineAt(edge.line, make(edge.verb))]);
          return;
        }
        if (p && val("mode") === "Append process step") {
          patch(p.end, p.end, [
            (p.indent ?? "") +
              "then " +
              unique(sending ? "post" : "readMessage"),
            (p.indent ?? "") + make(sending ? "send" : "receive"),
          ]);
          return;
        }
        const prefix = a.indent.repeat(2);
        if (sending) {
          const name = val("sendNameValue");
          if (!valid(name)) {
            error("Enter an action identifier.");
            return;
          }
          patch(a.end, a.end, [
            a.indent + "action " + name + ":",
            prefix + make("send"),
          ]);
        } else
          patch(a.end, a.end, [
            a.indent + make("on"),
            ...linesFor($("statements").value, prefix),
          ]);
      },
      edge &&
        edge.item.kind === "action" &&
        edge.item.end === edge.item.line + 2
        ? () => {
            patch(edge.item.line, edge.item.end, []);
          }
        : null,
    );
    if (!edge) {
      const update = () => {
        $("sendName").hidden = !sending || val("mode") !== atIndex(modes, 0);
        $("handlerBody").hidden = sending || val("mode") !== atIndex(modes, 0);
        $("statements").required = !$("handlerBody").hidden;
      };
      $("mode").onchange = update;
      update();
    }
  }
  function member(a: Actor | Channel, target: HTMLElement) {
    if (a.kind === "channel") {
      messageType(a);
      return;
    }
    if (target.hasAttribute("data-add")) {
      chooser(a);
      return;
    }

    if (target.hasAttribute("data-step")) {
      process(a, a.process?.steps?.[Number(target.dataset.step)]);
      return;
    }
    const item = atIndex(a.items, Number(target.dataset.member));
    if (
      required(
        source().doc.heads.get(item.line),
        "source().doc.heads.get(item.line)",
      ) >
      item.line + 1
    ) {
      openExpressions(item.line);
      return;
    }
    if (item.kind === "process" && item === a.process) {
      openFlow(a);
      return;
    }
    if (item.kind === "var") {
      variable(a, item);
      return;
    }
    if (item.kind === "action" || item.kind === "on") {
      action(a, item);
      return;
    }
    getEditor().jump(item.line + 1);
  }
  return { actor, channel, addProcess, connect, member, process, rawProcess };
}
