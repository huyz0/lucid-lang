import { atIndex, elementOf, formValue, required } from "./guards.ts";
import type * as T from "./types.ts";
import type {
  Expression as Expr,
  ExpressionTuple,
} from "./expression-model.ts";
type ParseCallback = (tree: ExpressionTuple[] | null) => void;
type ReadCallback = (roots: Expr[] | null) => void;
import { propertyName } from "./machine.ts";
import { bindDeclaration } from "./inline.ts";
import { badge } from "./problem-ui.ts";
import { sourceSpan, selectVisual } from "./selection.ts";
import { layer } from "./layers.ts";
import {
  project,
  operator,
  changeOperator,
  splitLines,
  families,
} from "./expression-model.ts";

export function createExpressions({
  $,
  icon,
  esc,
  modal,
  dialog,
  getEditor,
  createWorker,
  toast,
}: T.UI & { createWorker: () => Worker }) {
  const host = $("expressions");
  let worker: Worker | null,
    version = 0,
    current: T.Draft,
    roots: Expr[] = [],
    selected = 0,
    pending: ParseCallback,
    rev = 0;
  const selection = new WeakMap<T.Draft, number>();
  const active = () => $("builder").classList.contains("expressing");
  const lineAt = (pos: number) => getEditor().state.doc.lineAt(pos);
  function parse(source: string, callback: ParseCallback) {
    if (!worker) {
      worker = createWorker();
      worker.onmessage = ({
        data,
      }: MessageEvent<{ id: number; tree: ExpressionTuple[] | null }>) => {
        if (data.id === version) pending(data.tree);
      };
      worker.onerror = () => {
        worker?.terminate();
        worker = null;
        pending(null);
      };
    }
    pending = callback;
    worker.postMessage({ id: ++version, source });
  }
  // Navigation and the expression panel share a projection of the same source.
  let cachedSource: string,
    cachedRoots: Expr[] | null,
    reading: {
      source: string;
      version: number;
      callbacks: ReadCallback[];
    } | null;
  function readRoots(source: string, callback: ReadCallback) {
    if (source === cachedSource) {
      callback(cachedRoots);
      return;
    }
    if (reading?.source === source && reading.version === version) {
      reading.callbacks.push(callback);
      return;
    }
    const callbacks = [callback];
    reading = { source, callbacks, version: version + 1 };
    parse(source, (tree) => {
      reading = null;
      cachedSource = source;
      cachedRoots = tree === null ? null : project(source, tree);
      for (const fn of callbacks) fn(cachedRoots);
    });
  }
  function locate(pos: number, candidates = roots) {
    const line = lineAt(pos);
    const exact = candidates.findIndex((r) => r.from <= pos && pos < r.to);
    return exact >= 0
      ? exact
      : candidates.findIndex((r) => r.from <= line.to && r.to >= line.from);
  }
  function sync(file: T.Draft, line?: number) {
    const source = file.source;
    const change = file !== current;
    current = file;
    roots = [];
    host.inert = true;
    const token = ++rev;
    readRoots(source, (tree) => {
      if (token !== rev || file.source !== source || !active()) return;
      host.inert = false;
      if (tree === null) {
        host.innerHTML =
          '<div class="flowEmpty">' +
          icon("CodeXml") +
          "<b>Waiting for valid syntax</b><small>Finish the expression in the editor. Check Validation for details.</small></div>";
        return;
      }
      roots = tree;
      const target =
        line != null
          ? getEditor().state.doc.line(line + 1).from
          : getEditor().state.selection.main.head;
      const found = locate(target);
      if (line != null && found < 0)
        toast("No editable expression on this line. Choose one from the list.");
      selected =
        found >= 0
          ? found
          : Math.min(selection.get(file) ?? 0, Math.max(0, roots.length - 1));
      render(change || line != null);
    });
  }
  let nodes: Expr[] = [];
  function rowFor(el: Element): HTMLElement {
    return (
      el.querySelector<HTMLElement>(":scope > .exprRow") ||
      elementOf(el, HTMLElement)
    );
  }
  function follow(pos: number) {
    if (!active() || !roots.length || host.inert || dialog.open) return;
    const index = locate(pos);
    if (index >= 0 && index !== selected) {
      selected = index;
      render(true);
    }
    const editor = getEditor();
    if (index < 0) {
      selectVisual(editor, null, null, true);
      return;
    }
    const line = lineAt(pos);
    const entries = Array.from<HTMLElement>(
      host.querySelectorAll<HTMLElement>("[data-expr]"),
    ).map((el) => ({ el, n: atIndex(nodes, Number(el.dataset.expr)) }));
    const match =
      entries
        .filter(({ n }) => n.from <= pos && pos <= n.to)
        .sort((a, b) => a.n.to - a.n.from - (b.n.to - b.n.from))[0] ??
      entries.find(({ n }) => n.from >= line.from && n.from <= line.to) ??
      entries[0];
    if (match)
      selectVisual(editor, rowFor(match.el), sourceSpan(editor, match.n), true);
  }
  function render(reset: boolean) {
    const root = roots[selected],
      source = current.source;
    selection.set(current, selected);
    const oldScroll = reset
      ? 0
      : host.querySelector<HTMLElement>(".exprTree")?.scrollTop || 0;
    const options = roots
      .map((r, i) => {
        const line = lineAt(r.from);
        return (
          '<option value="' +
          i +
          '">' +
          line.number +
          " · " +
          esc(line.text.trim().slice(0, 88)) +
          "</option>"
        );
      })
      .join("");
    host.innerHTML =
      '<div class="exprHead"><select aria-label="Expression in source" id="exprChoose">' +
      options +
      '</select><button id="exprJump" title="Go to expression">' +
      icon("CodeXml") +
      '</button><button id="exprNew">' +
      icon("Plus") +
      'New</button></div><div class="exprTree"></div>';
    $("exprNew").onclick = () => {
      newExpression();
    };
    $("exprChoose").disabled = $("exprJump").disabled = !root;
    if (!root) {
      required(
        host.querySelector<HTMLElement>(".exprTree"),
        ".exprTree",
      ).innerHTML =
        '<div class="flowEmpty"><b>No expressions yet</b><small>Use New to build a definition or property.</small></div>';
      return;
    }
    $("exprChoose").value = String(selected);
    $("exprChoose").onchange = () => {
      selected = +$("exprChoose").value;
      render(true);
      getEditor().jump(lineAt(root.from).number);
    };
    $("exprJump").onclick = () => {
      getEditor().jump(lineAt(root.from).number);
    };
    nodes = [];
    const tool = (action: string, label: string, symbol: string) =>
      '<button data-act="' +
      action +
      '" title="' +
      label +
      '" aria-label="' +
      label +
      '">' +
      icon(symbol) +
      "</button>";
    function card(n: Expr, depth = 0): string {
      const id = nodes.push(n) - 1;
      const op = operator(n, source);
      const leaf = !n.children.length || depth > 30;
      const title = leaf ? n.text : (op?.name ?? n.kind);
      const choice =
        op && op.choices.length > 1
          ? '<select class="exprOp" aria-label="Change ' +
            esc(op.name) +
            ' operator">' +
            op.choices
              .map(
                (o) =>
                  "<option " +
                  (o === op.name ? "selected" : "") +
                  ">" +
                  esc(o) +
                  "</option>",
              )
              .join("") +
            "</select>"
          : "";
      let detail = "";
      if (n.kind === "quantifier")
        detail = source
          .slice(op?.to ?? n.from, atIndex(n.children, 0).from)
          .trim();
      if (n.kind === "field")
        detail = source.slice(atIndex(n.children, 0).to, n.to);
      if (n.kind === "call") detail = atIndex(n.children, 0).text + "(…)";
      if (n.kind === "record") detail = atIndex(n.text.split("{"), 0);
      const label =
        choice ||
        '<button class="exprValue" data-act="edit" title="Edit expression">' +
          esc(title) +
          "</button>";
      if (
        n.kind === "binary" &&
        choice &&
        n.children.every((c) => !c.children.length && c.text.length < 18)
      ) {
        const chip = (c: Expr) =>
          '<span data-expr="' +
          (nodes.push(c) - 1) +
          '"><button class="exprValue" data-act="edit" title="Edit ' +
          c.role.toLowerCase() +
          ' operand">' +
          esc(c.text) +
          "</button>" +
          tool("extend", "Combine or wrap", "Plus") +
          "</span>";
        return (
          `<div class="exprCard group" data-layer="${layer(depth)}" data-expr="` +
          id +
          '"><div class="exprRow compact"><small>' +
          esc(n.role) +
          "</small>" +
          chip(atIndex(n.children, 0)) +
          choice +
          chip(atIndex(n.children, 1)) +
          '<div class="space"></div>' +
          tool("edit", "Edit subexpression", "Pencil") +
          tool("extend", "Combine or wrap", "Plus") +
          "</div></div>"
        );
      }
      return `<div class="exprCard ${leaf ? "leaf" : "group"}" data-layer="${layer(depth)}" data-expr="${id}">
      <div class="exprRow">${leaf ? "" : tool("fold", "Collapse or expand", "ChevronDown")}<small>${esc(n.role)}</small>${label}${detail ? "<code>" + esc(detail) + "</code>" : ""}
      <div class="space"></div>${leaf ? "" : tool("edit", "Edit subexpression", "Pencil")}${tool("extend", "Combine or wrap", "Plus")}</div>
      ${leaf ? "" : '<div class="exprKids">' + n.children.map((child) => card(child, depth + 1)).join("") + "</div>"}</div>`;
    }
    const tree = required(
      host.querySelector<HTMLElement>(".exprTree"),
      ".exprTree",
    );
    tree.innerHTML =
      '<div class="exprCaption"><b>' +
      esc(root.role) +
      "</b><small>Line " +
      lineAt(root.from).number +
      '</small><div class="space"></div><button data-format>' +
      icon("ListTree") +
      "Split lines</button></div>" +
      card(root) +
      '<div class="exprPreview"><small>Lucid source</small><pre>' +
      esc(root.text) +
      "</pre></div>";
    const head = lineAt(root.from);
    const title =
      propertyName(head.text) ??
      head.text.match(/^\s*(?:const|def)\s+(\w+)/)?.[1];
    if (title != null) {
      const button = document.createElement("button"),
        label = document.createElement("span");
      label.textContent = title;
      button.append(label);
      button.className = "expressionName";
      required(
        tree.querySelector<HTMLElement>(".exprCaption b"),
        ".exprCaption b",
      ).after(button);
      bindDeclaration(button, label, head.number - 1, getEditor());
    }
    markIssues();
    tree.scrollTop = oldScroll;
    const indent = (n: Expr) =>
      required(
        lineAt(n.from).text.match(/^ */),
        "lineAt(n.from).text.match(/^ */)",
      )[0];
    const nodeOf = (el: Element) =>
      atIndex(
        nodes,
        Number(
          required(
            el.closest<HTMLElement>("[data-expr]"),
            'el.closest<HTMLElement>("[data-expr]")',
          ).dataset.expr,
        ),
      );
    tree.onchange = (e) => {
      if (!(e.target instanceof Element)) return;

      if (!(e.target instanceof HTMLSelectElement)) return;
      if (!e.target.matches(".exprOp")) return;
      const n = nodeOf(e.target),
        op = operator(n, source),
        next = e.target.value;
      if (!op) return;
      e.target.value = op.name;
      replace(n, changeOperator(source, n, op, next));
    };
    tree.onclick = (e) => {
      if (!(e.target instanceof Element)) return;

      if (e.target.closest<HTMLElement>("[data-format]")) {
        const target = root.kind === "unary" ? root.children[0] : root;
        if (!target) return;
        if (target.text.includes("#")) {
          toast("Use Edit to format a commented expression.");
          return;
        }
        replace(target, splitLines(target, source, indent(target)));
        return;
      }
      const b = e.target.closest<HTMLElement>("[data-act]");
      const el = e.target.closest<HTMLElement>("[data-expr]");
      if (el && (!b || (b.matches(".exprValue") && e.detail === 1))) {
        const editor = getEditor();
        selectVisual(editor, rowFor(el), sourceSpan(editor, nodeOf(el)));
        return;
      }
      if (!b) return;
      const n = nodeOf(b);
      switch (b.dataset.act) {
        case "fold":
          required(
            b.closest<HTMLElement>(".exprCard"),
            'b.closest<HTMLElement>(".exprCard")',
          ).classList.toggle("closed");
          break;
        case "edit":
          edit(n);
          break;
        case "extend":
          extend(n);
          break;
      }
    };
    function replace(n: Expr, value: string) {
      if (!value.trim()) {
        problem("Enter a value.");
        return;
      }
      if (value === n.text) {
        dialog.close();
        return;
      }
      commit(source.slice(0, n.from) + value + source.slice(n.to));
    }
    function problem(message: string) {
      const problem = document.getElementById("exprProblem");
      if (dialog.open && problem) problem.textContent = message;
      else toast(message);
    }
    function commit(next: string) {
      const target = current,
        token = rev,
        fromDialog = dialog.open;
      parse(next, (tree) => {
        if (
          token !== rev ||
          current !== target ||
          current.source !== source ||
          !active() ||
          (fromDialog && !dialog.open)
        )
          return;
        if (tree === null) {
          problem(
            "Lucid could not parse this change. Check brackets, names and operators.",
          );
          return;
        }
        const appended = next.startsWith(source) && tree.length > roots.length;
        dialog.close();
        getEditor().apply(next, appended ? next.length : undefined);
      });
    }
    function form(title: string, html: string, submit: () => void) {
      modal(
        title,
        '<div class="fields expressionForm">' +
          html +
          '<small id="exprProblem" class="bad"></small><button class="primary">Apply</button></div>',
        submit,
      );
    }
    function edit(n: Expr) {
      const names = [...new Set(source.match(/\b[a-zA-Z_]\w*\b/g) || [])].slice(
        0,
        160,
      );
      form(
        "Edit " + n.role.toLowerCase(),
        '<label>Lucid expression<textarea id="exprText" required spellcheck="false">' +
          esc(n.text) +
          '</textarea></label><small>Use parentheses around expressions that span multiple lines.</small><select id="exprInsert" aria-label="Insert symbol"><option value="">Insert a name…</option>' +
          names.map((name) => "<option>" + esc(name) + "</option>").join("") +
          "</select>",
        () => {
          let text = $("exprText").value.trim();
          if (text === n.text) {
            dialog.close();
            return;
          }
          if (n !== root && !/^[\w.]+$/.test(text)) text = "(" + text + ")";
          replace(n, text);
        },
      );
      const area = $("exprText");
      area.focus();
      area.select();
      $("exprInsert").onchange = () => {
        area.setRangeText(
          $("exprInsert").value,
          area.selectionStart,
          area.selectionEnd,
          "end",
        );
        area.focus();
        $("exprInsert").value = "";
      };
    }
    function extend(n: Expr) {
      const options = [
        "Combine",
        "Negate",
        "Function",
        "Conditional",
        "Quantify",
        "Group",
        "Split lines",
      ];
      if (n.children.length) options.push("Keep one part");
      form(
        "Build expression",
        '<label>Operation<select id="exprMode">' +
          options.map((o) => "<option>" + o + "</option>").join("") +
          '</select></label><div id="exprArgs"></div><pre id="exprDraft"></pre>',
        () => {
          replace(n, generate());
        },
      );
      const select = (name: string, id: string, choices: string[]) =>
        "<label>" +
        name +
        '<select id="' +
        id +
        '">' +
        choices.map((o) => "<option>" + esc(o) + "</option>").join("") +
        "</select></label>";
      const input = (name: string, id: string, value: string) =>
        "<label>" +
        name +
        '<input required id="' +
        id +
        '" value="' +
        esc(value) +
        '"></label>';
      const v = (id: string) => formValue($(id));
      const prefix = indent(n),
        tab = prefix + "    ";
      function generate() {
        const x = n.text;
        switch (v("exprMode")) {
          case "Combine":
            return (
              "(\n" +
              tab +
              "(" +
              x +
              ")\n" +
              tab +
              v("joinOp") +
              " (" +
              v("extra") +
              ")\n" +
              prefix +
              ")"
            );
          case "Negate":
            return "(not (" + x + "))";
          case "Function":
            return (
              v("fn") + "(" + x + (v("args") ? ", " + v("args") : "") + ")"
            );
          case "Conditional":
            return (
              "(\n" +
              tab +
              "(" +
              x +
              ") if (" +
              v("test") +
              ")\n" +
              tab +
              "else (" +
              v("otherwise") +
              ")\n" +
              prefix +
              ")"
            );
          case "Quantify":
            return (
              "(" +
              v("quant") +
              " " +
              v("binder") +
              " in " +
              v("domain") +
              ":\n" +
              tab +
              x +
              "\n" +
              prefix +
              ")"
            );
          case "Group":
            return "(" + x + ")";
          case "Split lines":
            return splitLines(n, source, prefix);
          case "Keep one part":
            return (
              "(" + atIndex(n.children, $("keep").selectedIndex).text + ")"
            );
          default:
            return n.text;
        }
      }
      function preview() {
        $("exprDraft").textContent = generate();
      }
      function refresh() {
        const args = $("exprArgs");
        args.innerHTML =
          {
            Combine:
              select("Operator", "joinOp", families.slice(0, 4).flat()) +
              '<label>Right expression<textarea id="extra" required>true</textarea></label>',
            Function:
              input("Function name", "fn", "len") +
              '<label>Additional arguments<input id="args" placeholder="Optional"></label>',
            Conditional:
              input("Condition", "test", "true") +
              input("Otherwise", "otherwise", "0"),
            Quantify:
              select("Quantifier", "quant", atIndex(families, 5)) +
              input("Bound name", "binder", "i") +
              input("Collection", "domain", "1..3"),
            "Keep one part": select(
              "Keep only",
              "keep",
              n.children.map((c) => c.role + " · " + c.text.slice(0, 55)),
            ),
          }[v("exprMode")] || "";
        args.oninput = preview;
        preview();
      }
      $("exprMode").onchange = refresh;
      refresh();
    }
    function newExpression() {
      form(
        "New expression",
        '<label>Kind<select id="exprKind"><option>Property</option><option>Definition</option></select></label><label>Name<input id="exprName" required value="safety"></label><label>Expression<textarea id="exprText" required>always true</textarea></label>',
        () => {
          const name = $("exprName").value.trim();
          if (!name || /["\\]/.test(name)) {
            problem("Enter a name without quotes or backslashes.");
            return;
          }
          const head =
            $("exprKind").value === "Property"
              ? 'expect "' + name + '": '
              : "def " + name + " = ";
          commit(
            source + (source ? "\n\n" : "") + head + $("exprText").value.trim(),
          );
        },
      );
      $("exprKind").onchange = () =>
        ($("exprText").value =
          $("exprKind").value === "Property" ? "always true" : "true");
    }
  }
  function markIssues() {
    host.querySelectorAll<HTMLElement>(".issueBadge").forEach((el) => {
      el.remove();
    });
    const editor = getEditor();
    if (host.inert || !roots.length || !editor.issues.length) return;
    const root = roots[selected];
    for (const el of host.querySelectorAll<HTMLElement>("[data-expr]")) {
      const node = atIndex(nodes, Number(el.dataset.expr));
      const inside = (n: Expr, d: { from: number }) =>
        d.from >= n.from && d.from < n.to;
      const hits = editor.issues.filter(
        (d) =>
          inside(node, d) ||
          (node === root && d.from <= root.from && d.to >= root.to),
      );
      badge(
        rowFor(el),
        hits,
        editor,
        icon,
        hits.every((d) => node.children.some((c) => inside(c, d))),
      );
    }
  }
  return { sync, follow, readRoots, locate, markIssues };
}
