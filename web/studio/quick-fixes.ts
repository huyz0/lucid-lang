import { atIndex, required } from "./guards.ts";
import type * as T from "./types.ts";
import type { Issue } from "./diagnostics.ts";
import type { Text } from "@codemirror/state";
import type { Diagnostic, Fix } from "./diagnostics.ts";
import { code } from "./machine.ts";

// Only offer local edits when the diagnostic and its source agree. In
// particular, a failed property is not an invitation to weaken the spec.
export function fixesFor(
  doc: Text,
  d: Diagnostic & { from: number; to: number },
) {
  const { from, to, message, help } = d;
  const line = doc.lineAt(from),
    token = doc.sliceString(from, to);
  const edits: Fix[] = [];
  function add(title: string, insert: string, start = from, end = to) {
    if (
      start < line.from ||
      end > line.to ||
      doc.sliceString(start, end) === insert
    )
      return;
    edits.push({ title, insert, from: start, to: end, line: line.number });
  }
  const left = doc.sliceString(line.from, from);
  const right = doc.sliceString(Math.min(to, line.to), line.to);
  function word(replacement: string, start = from, end = to) {
    const before = doc.sliceString(line.from, start);
    const after = doc.sliceString(end, line.to);
    add(
      "Use " + replacement,
      (/\w|[)\]]/.test(before.at(-1) ?? "") ? " " : "") +
        replacement +
        (after && !/^\s/.test(after) ? " " : ""),
      start,
      end,
    );
  }
  if (d.severity === "warning") {
    // Make the fallback already in use explicit. Never remove a check.
    const setting = token.match(/^(engine|strategy|memory)( +)(\w+)$/);
    if (setting) {
      const key = atIndex(setting, 1),
        space = atIndex(setting, 2);
      const [value, reason] = required(
        (
          {
            engine: ["explore", "exhaustive `explore` engine was used"],
            strategy: ["random", "Only the `random` simulation strategy"],
            memory: ["exact", "Approximate memory is not implemented"],
          } as const
        )[key],
        "recognized checker setting",
      );
      if (message.includes(reason))
        add("Use " + key + " " + value, key + space + value);
    }
    if (token === "may pause" && message.includes("is not implemented yet")) {
      const open = left.match(/\s*\(\s*$/),
        close = right.match(/^\s*\)/);
      const prev = left.match(/,\s*$/),
        next = right.match(/^\s*,\s*/);
      const title = "Remove unsupported ‘may pause’";
      if (open && close)
        add(title, "", from - open[0].length, to + close[0].length);
      else if (prev) add(title, "", from - prev[0].length, to);
      else if (next) add(title, "", from, to + next[0].length);
    }
    return edits;
  }
  const suggestion = help?.match(/^did you mean `(\w+)`\?$/);
  if (suggestion && /^[a-zA-Z_]\w*$/.test(token))
    add("Change to " + atIndex(suggestion, 1), atIndex(suggestion, 1));
  if (
    message.endsWith("is not defined") &&
    /^(True|False|TRUE|FALSE)$/.test(token)
  )
    add("Use " + token.toLowerCase(), token.toLowerCase());
  if (message === "tabs are not allowed in indentation") {
    const indent = line.text.match(/^[ \t]+/)?.[0];
    if (indent)
      add(
        "Convert indentation to spaces",
        indent.replaceAll("\t", "    "),
        line.from,
        line.from + indent.length,
      );
  }
  const expected = message.match(/^expected '([:)\]}])'.*found end of line$/);
  if (expected) {
    const at = line.from + code(line.text).length;
    add("Insert ‘" + atIndex(expected, 1) + "’", atIndex(expected, 1), at, at);
  }
  if (token === "=" && help?.includes("to compare two values"))
    add("Compare with ==", "==");
  if (message === "a comparison on its own does nothing here") {
    add("Use as a guard", "when " + token);
    if (/^[a-zA-Z_]\w*\s*==[^=]/.test(token))
      add("Assign instead of comparing", token.replace("==", "="));
  }
  if (
    message.startsWith("expected an expression") &&
    ["&", "|"].includes(token) &&
    left.endsWith(token)
  )
    word(token === "&" ? "and" : "or", from - 1, to);
  if (
    message.includes("is not an operator in Lucid") &&
    ["!", "%"].includes(token)
  )
    word(token === "!" ? "not" : "mod");
  if (
    token === ";" &&
    message.startsWith("unexpected character") &&
    !code(right)
  )
    add("Remove trailing semicolon", "");
  const range = token.match(/^(-?\d+)\s*\.\.\s*(-?\d+)$/);
  if (
    range &&
    message.startsWith("the range ") &&
    message.endsWith(" is empty") &&
    Number(range[1]) > Number(range[2])
  )
    add("Swap range bounds", atIndex(range, 2) + ".." + atIndex(range, 1));
  if (/^symmetry +\w+$/.test(token) && message.startsWith("`symmetry` is")) {
    for (const value of ["auto", "off"])
      add("Set symmetry to " + value, "symmetry " + value);
  }
  return edits;
}

// The checker includes the actor name in this warning. Keep identifier
// names and suggested corrections significant for spelling diagnostics.
function occurrenceKey(issue: Issue) {
  const message = issue.message.startsWith(
    "`may pause` is not implemented yet;",
  )
    ? "unsupported actor pause"
    : issue.message;
  return JSON.stringify([
    issue.severity,
    message,
    issue.help,
    issue.fixes.map((edit) => edit.title),
  ]);
}

export function openFixes(
  editor: T.StudioEditor,
  hits: Issue[],
  anchor: import("./editor.ts").Anchor,
  icon: T.Icon,
  apply: (edit: Fix) => void,
  fromEditor: boolean,
) {
  const options = hits.flatMap((issue) =>
    issue.fixes.map((edit) => ({ issue, edit })),
  );
  if (!options.length) return;
  const origin = document.activeElement?.closest<HTMLElement>(".issueFix");
  const multipleLines =
    new Set(options.map((option) => option.edit.line)).size > 1;
  const menu = document.createElement("div");
  menu.id = "quickFixes";
  menu.popover = "auto";
  menu.setAttribute("role", "menu");
  menu.setAttribute("aria-label", "Quick fixes");
  menu.innerHTML =
    '<div class="fixHeader">' +
    icon("Lightbulb") +
    "Quick fixes<small>Enter to apply</small></div>";
  const doc = editor.state.doc;
  const preview = document.createElement("div");
  preview.className = "fixPreview";
  const buttons = options.map(({ issue, edit }) => {
    const button = document.createElement("button");
    button.setAttribute("role", "menuitem");
    button.textContent = multipleLines
      ? "Line " + edit.line + " · " + edit.title
      : edit.title;
    button.onfocus = () => {
      const line = doc.line(edit.line);
      const before = line.text;
      const after =
        before.slice(0, edit.from - line.from) +
        edit.insert +
        before.slice(edit.to - line.from);
      const label = document.createElement("small");
      label.textContent = "Line " + edit.line + " · " + issue.message;
      preview.replaceChildren(label);
      for (const [sign, text] of [
        ["−", before],
        ["+", after],
      ] as const) {
        const row = document.createElement("code");
        row.dataset.sign = sign;
        row.textContent = text.replaceAll("\t", "→   ");
        preview.append(row);
      }
    };
    button.onpointermove = () => {
      button.focus({ preventScroll: true });
    };
    button.onclick = () => {
      menu.hidePopover();
      if (editor.state.doc === doc && editor.issues.includes(issue))
        apply(edit);
    };
    menu.append(button);
    return button;
  });
  function review(
    label: string,
    issues: Issue[],
    scope: string,
    description: string,
  ) {
    const all = document.createElement("button");
    all.className = "reviewAll";
    all.setAttribute("role", "menuitem");
    all.setAttribute("aria-haspopup", "dialog");
    all.textContent = label;
    all.onpointermove = () => {
      all.focus({ preventScroll: true });
    };
    all.onfocus = () => {
      preview.replaceChildren();
      const info = document.createElement("small");
      info.textContent = description;
      preview.append(info);
    };
    all.onclick = () => {
      menu.hidePopover();
      if (editor.state.doc === doc) editor.fixAll(issues, scope);
    };
    menu.append(all);
    buttons.push(all);
  }
  if (hits.length > 1) {
    review(
      "Fix all in this group…",
      hits,
      "Selected group",
      "Review changes for " + hits.length + " diagnostics before applying.",
    );
  }
  if (fromEditor) {
    const groups = new Map<string, Issue[]>();
    for (const issue of editor.issues) {
      if (!issue.fixes.length) continue;
      const key = occurrenceKey(issue);
      if (!groups.has(key)) groups.set(key, []);
      required(groups.get(key), "groups.get(key)").push(issue);
    }
    for (const hit of hits) {
      const key = occurrenceKey(hit),
        matches = groups.get(key);
      if (!matches || matches.length < 2) continue;
      groups.delete(key);
      const kind = hit.severity === "warning" ? "warnings" : "errors";
      const name =
        hit.fixes.length === 1 ? atIndex(hit.fixes, 0).title : hit.message;
      review(
        "Fix all occurrences (" + matches.length + ") · " + name + "…",
        matches,
        "Matching " + kind,
        "Review " +
          matches.length +
          " matching " +
          kind +
          " in this specification. " +
          hit.message,
      );
    }
    review(
      "Fix all in this specification…",
      editor.issues,
      "Current specification",
      "Review all errors and warnings with available fixes in the current specification.",
    );
  }
  menu.append(preview);
  menu.onkeydown = (e) => {
    const index = buttons.findIndex(
      (button) => button === document.activeElement,
    );
    if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      e.preventDefault();
      atIndex(
        buttons,
        (index + (e.key === "ArrowUp" ? -1 : 1) + buttons.length) %
          buttons.length,
      ).focus();
    }
    if (e.key === "Escape") {
      e.preventDefault();
      e.stopPropagation();
      menu.hidePopover();
      if (origin?.isConnected) origin.focus({ preventScroll: true });
      else editor.focus();
    }
  };
  menu.ontoggle = (e) => {
    if (e.newState === "closed") menu.remove();
  };
  document.body.append(menu);
  menu.showPopover();
  atIndex(buttons, 0).focus({ preventScroll: true });
  const left = Math.max(
    8,
    Math.min(anchor.left, innerWidth - menu.offsetWidth - 8),
  );
  const below = anchor.bottom + 5;
  const top =
    below + menu.offsetHeight < innerHeight - 8
      ? below
      : Math.max(8, anchor.top - menu.offsetHeight - 5);
  menu.style.left = left + "px";
  menu.style.top = top + "px";
}
