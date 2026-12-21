import { required } from "./guards.ts";
import type * as T from "./types.ts";
import type { Fix } from "./diagnostics.ts";
// Every range is relative to the same CodeMirror document. Deduplicate
// identical proposals and reject any remaining overlapping replacements.
export function planEdits(choices: (Fix | null)[]) {
  const edits = [
    ...new Map(
      choices
        .filter((edit) => edit !== null)
        .map((edit) => [
          JSON.stringify([edit.from, edit.to, edit.insert]),
          edit,
        ]),
    ).values(),
  ].sort((a, b) => a.from - b.from || a.to - b.to);
  const conflicts = new Set<number>();
  let last;
  for (const edit of edits) {
    if (last && (last.to > edit.from || last.from === edit.from)) {
      conflicts.add(last.line);
      conflicts.add(edit.line);
    }
    if (!last || last.to <= edit.to) last = edit;
  }
  return { edits, conflicts };
}

function element<K extends keyof HTMLElementTagNameMap>(
  tag: K,
  text?: string | null,
  cls?: string,
) {
  const el = document.createElement(tag);
  if (text != null) el.textContent = text;
  if (cls) el.className = cls;
  return el;
}

export function reviewFixes(
  editor: import("./editor.ts").StudioEditor,
  hits: import("./diagnostics.ts").Issue[],
  scope: string,
  modal: T.Modal,
  dialog: HTMLDialogElement,
) {
  const state = editor.state,
    doc = state.doc;
  const problems = editor.issues;
  if (!hits.length || hits.some((d) => !problems.includes(d))) return;
  modal(
    "Fix all · " + scope,
    '<div id="fixReview"><div class="reviewSummary" aria-live="polite"></div><div class="reviewList"></div><div class="reviewActions"><button type="button">Cancel</button><button type="submit" class="primary"></button></div></div>',
    () => {
      if (editor.state.doc !== doc || editor.issues !== problems) {
        summary.textContent =
          "The model changed. Reopen Fix all to refresh the preview.";
        apply.disabled = true;
        return;
      }
      if (apply.disabled) return;
      dialog.close();
      editor.applyFixes(plan.edits);
    },
  );
  const root = required(
    dialog.querySelector<HTMLElement>("#fixReview"),
    "#fixReview",
  );
  const summary = required(
    root.querySelector<HTMLElement>(".reviewSummary"),
    ".reviewSummary",
  );
  const list = required(
    root.querySelector<HTMLElement>(".reviewList"),
    ".reviewList",
  );
  const apply = required(
    root.querySelector<HTMLButtonElement>(".primary"),
    ".primary",
  );
  required(
    root.querySelector<HTMLButtonElement>('[type="button"]'),
    '[type="button"]',
  ).onclick = () => {
    dialog.close();
  };
  const groups = new Map<
      number,
      { section: HTMLElement; preview: HTMLElement }
    >(),
    choices: (Fix | null)[] = [];
  let plan: ReturnType<typeof planEdits>;
  for (const issue of [...hits].sort((a, b) => a.from - b.from)) {
    let block = groups.get(issue.line);
    if (!block) {
      const section = element("section");
      const preview = element("div", null, "fixPreview");
      const title = element("b", "Line " + issue.line);
      section.append(title, preview);
      list.append(section);
      block = { section, preview };
      groups.set(issue.line, block);
    }
    const row = element("label", null, "reviewItem");
    const msg = element("span", issue.message);
    const severity = issue.severity === "warning" ? "Warning" : "Error";
    msg.prepend(
      element(
        "strong",
        severity + " · ",
        severity === "Warning" ? "warn" : "bad",
      ),
    );
    const index = choices.length;
    const [first] = issue.fixes;
    choices.push(first && issue.fixes.length === 1 ? first : null);
    if (first && issue.fixes.length === 1) {
      const box = element("input");
      box.type = "checkbox";
      box.checked = true;
      box.onchange = () => {
        choices[index] = box.checked ? first : null;
        refresh();
      };
      msg.append(element("small", first.title));
      row.append(box, msg);
    } else if (first) {
      const select = element("select");
      select.add(new Option("Choose a fix or skip", ""));
      issue.fixes.forEach((edit, i) => {
        select.add(new Option(edit.title, String(i)));
      });
      select.onchange = () => {
        choices[index] = issue.fixes[Number(select.value)] ?? null;
        refresh();
      };
      row.append(msg, select);
    } else {
      msg.append(element("small", "Manual review required"));
      row.append(msg);
    }
    block.section.insertBefore(row, block.preview);
  }
  function refresh() {
    plan = planEdits(choices);
    const { edits, conflicts } = plan;
    const skipped = choices.filter((c) => !c).length;
    const byLine = new Map<number, Fix[]>();
    for (const edit of edits) {
      if (!byLine.has(edit.line)) byLine.set(edit.line, []);
      required(byLine.get(edit.line), "byLine.get(edit.line)").push(edit);
    }
    for (const [number, { preview }] of groups) {
      preview.replaceChildren();
      if (conflicts.has(number)) {
        preview.append(
          element(
            "span",
            "These edits overlap. Deselect one before applying.",
            "warn",
          ),
        );
        continue;
      }
      if (!byLine.has(number)) continue;
      const line = doc.line(number);
      let after = line.text;
      for (const { from, to, insert } of required(
        byLine.get(number),
        "byLine.get(number)",
      ).reverse()) {
        after =
          after.slice(0, from - line.from) +
          insert +
          after.slice(to - line.from);
      }
      for (const [sign, text] of [
        ["−", line.text],
        ["+", after],
      ] as const) {
        const code = element("code", text.replaceAll("\t", "→   "));
        code.dataset.sign = sign;
        preview.append(code);
      }
    }
    summary.textContent = conflicts.size
      ? "Resolve overlapping changes before applying."
      : edits.length +
        " change" +
        (edits.length === 1 ? "" : "s") +
        " on " +
        byLine.size +
        " line" +
        (byLine.size === 1 ? "" : "s") +
        (skipped ? " · " + skipped + " skipped" : "");
    apply.disabled = !edits.length || conflicts.size > 0;
    apply.textContent =
      "Apply " + edits.length + " change" + (edits.length === 1 ? "" : "s");
  }
  refresh();
}
