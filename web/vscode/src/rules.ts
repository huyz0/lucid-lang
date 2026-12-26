// The rules of a model as its text has them, for files that nobody has opened.

export interface Rule {
  name: string;
  /** Counted from 0. */
  line: number;
}

const unescape = (text: string) =>
  text.replace(/\\(.)/g, (_, c: string) => ({ n: "\n", t: "\t" })[c] ?? c);

const DECLARATION =
  /^(model|const|type|var|def|action|actor|channel|monitor|expect|scenario|view|check|use|refines|assume|done|fair|strongly\s+fair)\b/;

/** The lines of a text without comments. What is in brackets is one line. */
function statements(text: string) {
  const found: { source: string; line: number }[] = [];
  let open = 0;
  for (const [line, whole] of text.split(/\r?\n/).entries()) {
    const parts = whole.match(/"(?:\\.|[^"\\])*"?|#.*|[^"#]+/g) ?? [];
    const kept = parts.filter((part) => !part.startsWith("#"));
    const source = kept.join("");
    const last = found.at(-1);
    // A bracket that is never closed ends at the next declaration.
    if (open > 0 && last && !DECLARATION.test(source))
      last.source += ` ${source}`;
    else {
      open = 0;
      if (source.trim() !== "") found.push({ source, line });
    }
    const code = kept.filter((part) => !part.startsWith('"')).join("");
    open += (code.match(/[([{]/g) ?? []).length;
    open = Math.max(0, open - (code.match(/[)\]}]/g) ?? []).length);
  }
  return found;
}

export function rules(text: string): Rule[] {
  const found: Rule[] = [];
  // Each rule of a monitor is one, under the name that the checker gives it.
  // They are at the first level inside of it, unlike an `assert` in `on`.
  let monitor: string | undefined;
  let level: string | undefined;
  for (const { source, line } of statements(text)) {
    const indent = /^\s*/.exec(source)?.[0] ?? "";
    if (indent === "") {
      const rule = /^(expect|scenario|monitor)\s+"((?:\\.|[^"\\])*)"/.exec(
        source,
      );
      const name = unescape(rule?.[2] ?? "");
      monitor = rule?.[1] === "monitor" ? name : undefined;
      level = undefined;
      if (rule?.[1] === "expect") found.push({ name, line });
      if (rule?.[1] === "scenario") {
        found.push({ name: `scenario: ${name}`, line });
      }
    } else if (monitor !== undefined) {
      level ??= indent;
      if (indent !== level) continue;
      const kind = /^\s*(assert|pending)\b/.exec(source)?.[1];
      if (kind === "pending") {
        found.push({ name: `${monitor} (not pending forever)`, line });
      } else if (kind === "assert") {
        const said = /,\s*"((?:\\.|[^"\\])*)"\s*$/.exec(source)?.[1];
        const what = said === undefined ? "assertion" : unescape(said);
        found.push({ name: `${monitor}: ${what}`, line });
      }
    }
  }
  return found;
}
