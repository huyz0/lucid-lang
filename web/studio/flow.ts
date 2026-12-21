import { atIndex, elementOf, required } from "./guards.ts";
import type * as T from "./types.ts";
import type { FlowNode } from "./flow-model.ts";
import { bindDeclaration } from "./inline.ts";
import { badge } from "./problem-ui.ts";
import { sourceSpan, selectVisual } from "./selection.ts";
import { layer } from "./layers.ts";
import { processTree, childIndent, lastLine, moveBlock } from "./flow-model.ts";

const choices: Record<string, string> = {
  statement: "Statement",
  if: "If",
  loop: "Loop",
  for: "For each",
  match: "Match",
  then: "Step",
  when: "Wait until",
  stop: "Stop",
  elif: "Else if",
  else: "Else",
  case: "Case",
};
const descriptions: Record<string, string> = {
  statement: "Lucid statement",
  if: "Condition",
  elif: "Condition",
  match: "Expression",
  case: "Pattern",
  for: "Iterator and collection",
  then: "Step label",
  when: "Condition",
};
const defaults: Record<string, string> = {
  if: "true",
  elif: "false",
  for: "i in 1..3",
  match: "true",
  case: "true",
  then: "next_step",
  when: "true",
  statement: "assert true",
};
const regular = [
  "statement",
  "if",
  "loop",
  "for",
  "match",
  "then",
  "when",
  "stop",
];
const blocks = ["if", "elif", "else", "case", "match", "loop", "for"];
export function createFlow({
  openExpressions,
  $,
  icon,
  esc,
  modal,
  apply,
  field,
  buttons,
  error,
  getEditor,
  toast,
}: T.FormUI) {
  const panel = $("flow");
  let drag: FlowNode | null, focusLine: number | null;
  function show(
    doc: T.ParsedSpec,
    m: T.SystemModel,
    info: { owner?: string },
    forms: ReturnType<typeof import("./system-forms.ts").systemForms>,
  ) {
    const owners = m.actors.filter((a) => a.process);
    const selectedActor =
      owners.find((a) => a.name === info.owner) || owners[0];
    if (!selectedActor) {
      panel.innerHTML =
        '<div class="flowEmpty">' +
        icon("Workflow") +
        '<b>Start a process</b><small>A process belongs to an actor. Add one to begin.</small><button class="primary" id="beginFlow">' +
        (m.actors.length ? "Add process" : "Add actor") +
        "</button></div>";
      $("beginFlow").onclick = () => {
        if (m.actors.length) forms.addProcess();
        else forms.actor();
      };
      return;
    }
    const actor = selectedActor;
    info.owner = actor.name;
    const { root, byLine } = processTree(doc, actor);
    const tag = (
      node: FlowNode,
      action: string,
      title: string,
      symbol: string,
    ) =>
      `<button data-op="${action}" title="${esc(title)}" aria-label="${esc(title)}">${icon(symbol)}</button>`;
    function row(n: FlowNode, depth = 0): string {
      const type = n.kind,
        block = n.block || n.children.length;
      const canMove = !n.owner && type !== "case";
      const name = type === "statement" ? "" : choices[type];
      const controls = block
        ? tag(n, "inside", type === "match" ? "Add case" : "Add inside", "Plus")
        : "";
      const group =
        type === "if"
          ? '<button class="branch" data-op="branch">+ Branch</button>'
          : "";
      return `<div class="flowNode ${type}" data-layer="${layer(depth)}" data-line="${n.line}" data-end="${lastLine(n)}" data-head-end="${n.headEnd ?? n.line + 1}">
       <div class="flowRow" data-drop="before">
       ${canMove ? '<button class="grip" draggable="true" title="Drag before a block or into a group">⠿</button>' : ""}
       ${block ? tag(n, "fold", "Fold or expand", "ChevronDown") : ""}
       <button class="flowText" data-op="edit" title="${esc(n.text)}">${name ? "<strong>" + name + "</strong>" : ""}<code>${esc(n.value)}</code></button>
       ${["if", "elif", "for", "match", "when", "statement"].includes(type) ? '<button class="fx" title="Build expression" data-op="expr">ƒx</button>' : ""}${group}${controls}
       <button class="lineLink" title="Go to source" data-op="jump">${n.line + 1}</button></div>
       ${block ? '<div class="flowChildren">' + n.children.map((child) => row(child, depth + 1)).join("") + '<button data-drop="inside" class="append" data-op="inside">+ ' + (type === "match" ? "Case" : "Add here") + "</button></div>" : ""}
       <div class="alternatives">${n.branches.map((branch) => row(branch, depth + 1)).join("")}</div>
     </div>`;
    }
    const scroll = panel.scrollTop;
    panel.innerHTML = `<div class="flowHead"><select id="owner" aria-label="Process owner"></select><button id="processLabel"><span>${esc(required(actor.process, "actor.process").label || "Process")}</span></button><div class="space"></div><button id="rawProcess">${icon("CodeXml")} Body</button><button id="appendFlow">${icon("Plus")} Block</button></div>
   <div class="flowTree" data-line="${root.line}">${root.children.map((child) => row(child)).join("")}<button class="append" data-drop="inside" data-op="inside">+ Add block</button></div>`;
    bindDeclaration(
      $("processLabel"),
      elementOf($("processLabel").firstElementChild, HTMLElement),
      root.line,
      getEditor(),
    );
    for (const node of panel.querySelectorAll<HTMLElement>(".flowNode.then")) {
      const button = required(
        node.querySelector<HTMLButtonElement>(".flowText"),
        ".flowText",
      );
      bindDeclaration(
        button,
        required(button.querySelector("code"), "code"),
        +required(node.dataset.line, "node.dataset.line"),
        getEditor(),
      );
    }
    markFlow(panel, getEditor(), icon);
    panel.scrollTop = scroll;
    $("owner").replaceChildren(
      ...owners.map((a) => new Option(a.name, a.name)),
    );
    $("owner").value = actor.name;
    $("owner").onchange = () => {
      info.owner = $("owner").value;
      show(doc, m, info, forms);
    };
    $("rawProcess").onclick = () => {
      forms.rawProcess(actor);
    };
    $("appendFlow").onclick = () => {
      add(root);
    };
    if (focusLine != null) {
      const target = panel.querySelector('[data-line="' + focusLine + '"]');
      target?.scrollIntoView({ block: "nearest" });
      target?.classList.add("justChanged");
      focusLine = null;
    }
    function patch(start: number, end: number, rows: string[]) {
      const lines = doc.lines.slice();
      lines.splice(start, end - start, ...rows);
      focusLine = start;
      apply(lines.join("\n"));
    }
    function add(parent: FlowNode, before?: FlowNode, branch?: FlowNode) {
      const kinds = branch
        ? branch.branches.some((n) => n.kind === "else")
          ? ["elif"]
          : ["elif", "else"]
        : parent.kind === "match"
          ? ["case"]
          : regular;
      const select = kinds
        .map(
          (k) => '<option value="' + k + '">' + (choices[k] ?? k) + "</option>",
        )
        .join("");
      modal(
        branch ? "Add branch" : "Add block",
        '<div class="fields"><label>Block type<select id="blockType">' +
          select +
          '</select></label><div id="arguments"></div>' +
          buttons("Insert block") +
          "</div>",
        () => {
          const kind = $("blockType").value;
          const indent = branch ? branch.indent : childIndent(parent, actor);
          const at = branch
            ? (branch.branches.find((b) => b.kind === "else")?.line ??
              lastLine(branch))
            : (before?.line ?? parent.end);
          const value = document
            .querySelector<HTMLInputElement>("#expression")
            ?.value.trim();
          const head = header(kind, value);
          if (!head) {
            error("Enter a value.");
            return;
          }
          const rows = [indent + head];
          if (blocks.includes(kind)) {
            let prefix = indent + actor.indent;
            if (kind === "match") {
              rows.push(prefix + "case " + $("pattern").value.trim() + ":");
              prefix += actor.indent;
            }
            rows.push(prefix + $("firstStatement").value.trim());
          }
          patch(at, at, rows);
        },
      );
      const refresh = () => {
        const kind = $("blockType").value;
        $("arguments").innerHTML =
          (descriptions[kind]
            ? field(
                descriptions[kind] ?? kind,
                "expression",
                defaults[kind] ?? "",
              )
            : "") +
          (kind === "match" ? field("First case", "pattern", "true") : "") +
          (blocks.includes(kind)
            ? field("First statement", "firstStatement", "assert true")
            : "");
      };
      $("blockType").onchange = refresh;
      refresh();
    }
    function header(kind: string, value = "") {
      if (descriptions[kind] && !value) return "";
      if (kind === "statement") return value;
      return (
        kind + (value ? " " + value : "") + (blocks.includes(kind) ? ":" : "")
      );
    }
    function edit(n: FlowNode) {
      const canWrap = !n.owner && n.kind !== "case";
      const fields = descriptions[n.kind]
        ? field(
            descriptions[n.kind] ?? n.kind,
            "expression",
            n.value ?? "",
            n.kind === "then" ? "" : "required",
          )
        : "<small>Changes to this block include its nested statements.</small>";
      modal(
        "Edit " + (choices[n.kind] ?? n.kind).toLowerCase(),
        '<div class="fields">' +
          fields +
          (canWrap
            ? '<div class="flowActions"><button id="insertBefore" type="button">Insert before</button><button id="wrap" type="button">Wrap in…</button></div>'
            : "") +
          buttons("Apply", true) +
          "</div>",
        () => {
          const value = document
            .querySelector<HTMLInputElement>("#expression")
            ?.value.trim();
          const head =
            n.kind === "then" && !value ? "then" : header(n.kind, value);
          if (!head) {
            error("Enter a value.");
            return;
          }
          patch(n.line, n.line + 1, [
            n.indent +
              head +
              atIndex(doc.lines, n.line).slice(
                atIndex(doc.clean, n.line).length,
              ),
          ]);
        },
      );
      $("remove").onclick = () => {
        if (!$("remove").dataset.confirm) {
          $("remove").dataset.confirm = "1";
          $("remove").textContent = "Confirm delete";
          return;
        }
        if (!n.owner && required(n.parent, "n.parent").children.length === 1) {
          error("Add a replacement before removing the only block.");
          return;
        }
        patch(n.line, lastLine(n), []);
      };
      if (canWrap) {
        $("insertBefore").onclick = () => {
          add(required(n.parent, "n.parent"), n);
        };
        $("wrap").onclick = () => {
          modal(
            "Wrap block",
            '<div class="fields"><label>Wrapper<select id="wrapper"><option>loop</option><option>if</option><option>for</option></select></label><div id="wrapArgs"></div>' +
              buttons("Wrap") +
              "</div>",
            () => {
              const head = header(
                $("wrapper").value,
                document
                  .querySelector<HTMLInputElement>("#expression")
                  ?.value.trim(),
              );
              if (!head) {
                error("Enter an expression.");
                return;
              }
              patch(n.line, lastLine(n), [
                n.indent + head,
                ...doc.lines
                  .slice(n.line, lastLine(n))
                  .map((s) => (s ? actor.indent + s : s)),
              ]);
            },
          );
          $("wrapper").onchange = () => {
            const kind = $("wrapper").value;
            $("wrapArgs").innerHTML =
              kind === "loop"
                ? ""
                : field(
                    descriptions[kind] ?? kind,
                    "expression",
                    defaults[kind] ?? "",
                  );
          };
        };
      }
    }
    function nodeOf(el: Element) {
      return required(
        byLine.get(
          Number(
            required(
              el.closest<HTMLElement>("[data-line]"),
              'el.closest<HTMLElement>("[data-line]")',
            ).dataset.line,
          ),
        ),
        "flow.ts value",
      );
    }
    panel.onclick = (e) => {
      if (!(e.target instanceof Element)) return;

      const button = e.target.closest<HTMLElement>("[data-op]");
      if (e.detail > 1 && e.target.closest<HTMLElement>("[data-rename]"))
        return;
      const row = e.target.closest<HTMLElement>(".flowRow");
      if (
        row &&
        (!button || (button.dataset.op === "edit" && e.detail === 1))
      ) {
        const block = required(row.parentElement, "row.parentElement");
        const editor = getEditor();
        selectVisual(
          editor,
          row,
          sourceSpan(editor, {
            line: +required(block.dataset.line, "block.dataset.line"),
            end: +required(block.dataset.end, "block.dataset.end"),
          }),
        );
        return;
      }
      if (!button) return;
      const n = nodeOf(button);
      switch (button.dataset.op) {
        case "branch": {
          add(required(n.parent, "n.parent"), undefined, n);
          return;
        }
        case "inside": {
          add(n);
          return;
        }
        case "jump": {
          getEditor().jump(n.line + 1);
          return;
        }
        case "expr": {
          openExpressions(n.line);
          return;
        }
        case "edit":
          if (required(n.headEnd, "n.headEnd") > n.line + 1) {
            openExpressions(n.line);
            return;
          }
          {
            edit(n);
            return;
          }
        case "fold":
          required(
            button.closest<HTMLElement>(".flowNode"),
            'button.closest<HTMLElement>(".flowNode")',
          ).classList.toggle("folded");
      }
    };
    panel.ondragstart = (e) => {
      if (!(e.target instanceof Element)) return;

      if (!e.target.closest<HTMLElement>(".grip")) return;
      if (!e.dataTransfer) return;
      drag = nodeOf(e.target);
      e.dataTransfer.setData("text/plain", drag.text ?? "");
      e.dataTransfer.effectAllowed = "move";
    };
    const clear = () => {
      panel.querySelectorAll<HTMLElement>(".landing").forEach((el) => {
        el.classList.remove("landing");
      });
    };
    panel.ondragover = (e) => {
      if (!(e.target instanceof Element)) return;

      if (!drag) return;
      e.preventDefault();
      clear();
      e.target.closest<HTMLElement>("[data-drop]")?.classList.add("landing");
    };
    panel.ondragend = () => {
      drag = null;
      clear();
    };
    panel.ondrop = (e) => {
      if (!(e.target instanceof Element)) return;

      e.preventDefault();
      clear();
      const drop = e.target.closest<HTMLElement>("[data-drop]");
      if (!drag || !drop) return;
      const n = nodeOf(drop),
        inside = drop.dataset.drop === "inside";
      const text = moveBlock(
        doc,
        actor,
        drag,
        inside ? n : required(n.parent, "n.parent"),
        inside ? n.end : (n.owner?.line ?? n.line),
      );
      drag = null;
      if (text) getEditor().apply(text);
      else toast("Choose another position outside the moving block.");
    };
  }
  return show;
}

export function markFlow(
  panel: HTMLElement,
  editor: T.StudioEditor,
  icon: T.Icon,
) {
  panel.querySelectorAll<HTMLElement>(".issueBadge").forEach((el) => {
    el.remove();
  });
  if (!editor.issues.length) return;
  for (const node of panel.querySelectorAll<HTMLElement>(".flowNode")) {
    const hits = editor.issues.filter(
      (d) =>
        d.line > +required(node.dataset.line, "node.dataset.line") &&
        d.line <= +required(node.dataset.end, "node.dataset.end"),
    );
    badge(
      elementOf(node.firstElementChild, HTMLElement),
      hits,
      editor,
      icon,
      !hits.some(
        (d) =>
          d.line <= +required(node.dataset.headEnd, "node.dataset.headEnd"),
      ),
    );
  }
}
