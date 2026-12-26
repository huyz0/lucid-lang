import * as v from "valibot";
import { required } from "./guards.ts";
import type * as T from "./types.ts";
import type {
  Completion,
  CompletionContext,
  CompletionResult,
} from "@codemirror/autocomplete";
const candidates = v.object({
  context: v.string(),
  expected: v.exactOptional(v.string()),
  keywords: v.array(v.string()),
  symbols: v.array(
    v.tuple([v.string(), v.string(), v.string(), v.number(), v.boolean()]),
  ),
});
import {
  autocompletion,
  acceptCompletion,
  startCompletion,
  snippetCompletion,
  hasNextSnippetField,
} from "@codemirror/autocomplete";
import { keymap, EditorView } from "@codemirror/view";
import { Prec } from "@codemirror/state";
import { completions } from "./pkg/qedo_wasm_viz.js";

const templates: Record<string, string> = {
  actor: "actor #{Worker}:\n\tprocess:\n\t\tassert #{true}",
  action: "action #{1:Update}:\n\twhen #{2:true}\n\tassert #{3:true}",
  process: "process:\n\tassert #{true}",
  loop: "loop:\n\tassert #{true}\n\tthen #{repeat}",
  for: "for #{i} in #{1..3}:\n\tassert #{true}",
  if: "if #{1:true}:\n\tassert #{2:true}",
  expect: 'expect "#{Property}": always #{true}',
  var: "var #{ready}: #{bool} = #{false}",
  const: "const #{1:Limit} = #{2:3}",
  def: "def #{valid} = #{true}",
  type: "type #{Phase} = #{idle} | #{active}",
  channel: "channel #{1:inbox}: #{2:Msg} max #{3:2}",
  "for each": "for each #{c} in #{Client}: #{true}",
};
const help: Record<string, string> = {
  actor: "Declare an actor with its own state and behavior.",
  action: "Define an atomic transition. Guards precede state changes.",
  process:
    "Describe an actor’s sequential behavior. Use then to separate atomic steps.",
  loop: "Repeat a process body. A step boundary lets other actors run.",
  for: "Run the body for each element in a finite domain.",
  if: "Run a block only when its condition holds.",
  expect: "Name a property for the checker to verify.",
  var: "Declare a state variable with a type and initial value.",
  const: "Give a fixed value a name. A check block can sweep its values.",
  def: "Give an expression a reusable name, with optional typed parameters.",
  type: "Declare a type, such as an enumeration of possible states.",
  channel: "Declare a bounded queue with a message type and capacity.",
  "for each": "Check the property separately for every member of a domain.",
  when: "Enable this step only if its guard holds.",
  then: "Start a new atomic step. Step-local bindings expire here.",
  assert: "Fail the check if this condition is false.",
  let: "Bind a value until the end of this step.",
  pick: "Choose a value nondeterministically from a finite domain.",
  match: "Select a branch by pattern.",
  case: "Handle a pattern in a match block.",
  on: "Handle an incoming message or event.",
  send: "Send a message on a channel.",
  receive: "Receive a matching message from a channel.",
  always: "The condition must hold in every reachable state.",
  possible: "At least one reachable state satisfies the condition.",
  eventually: "Every execution must reach a state satisfying the condition.",
  never: "The condition must never hold.",
  all: "Test a condition for every value in a domain.",
  some: "Test whether at least one value satisfies a condition.",
  id: "The current actor instance’s identifier.",
  me: "The actor instance running this behavior.",
  view: "Configure the visualization without changing the model’s behavior.",
  check: "Configure bounds and parameter sweeps.",
  model: "Set the model’s display name.",
  scenario: "Describe a sequence of events to explore.",
  fair: "One of these actions happens in the end, if one can keep changing the state.",
  "strongly fair":
    "One of these actions happens in the end, if one can change the state again and again.",
  monitor: "Observe events and check their history.",
  "state when": "Apply a color to reachable states satisfying a condition.",
  group: "Group graph states by one or more expressions.",
  show: "Display a computed value.",
  bool: "A Boolean value, true or false.",
  map: "Map each key in a finite domain to a typed value.",
};
const icons: Record<string, string> = {
  builtin: "CodeXml",
  actor: "Box",
  action: "Zap",
  var: "Variable",
  const: "Variable",
  state: "Circle",
  def: "CodeXml",
  local: "Variable",
  channel: "ArrowRightLeft",
  type: "Shapes",
  then: "StepForward",
  field: "Layers",
  snippet: "FileCode2",
};
const names: Record<string, string> = {
  builtin: "built-in",
  var: "variable",
  const: "constant",
  def: "definition",
  state: "variant",
  then: "step",
  local: "local",
  field: "field",
  snippet: "snippet",
};
function documentation(heading: string, body: string | null, footer: string) {
  return () => {
    const div = document.createElement("div");
    div.className = "suggestDocs";
    for (const [tag, text] of [
      ["strong", heading],
      ["code", body],
      ["small", footer],
    ] as const) {
      if (!text) continue;
      const item = document.createElement(tag);
      item.textContent = text;
      div.append(item);
    }
    return div;
  };
}
const builtins: Record<string, [string, string]> = {
  with: ["with(items, value)", "Return the set with this value added."],
  without: ["without(items, value)", "Return the set with this value removed."],
  range: [
    "range(start, end)",
    "List the integers from start up to, but excluding, end.",
  ],
  powerset: [
    "powerset(items)",
    "Return all subsets of a set of up to 16 elements.",
  ],
  closure: [
    "closure(relation)",
    "Find the transitive closure of a set of pairs.",
  ],
  reachable: [
    "reachable(relation, start, end)",
    "Test whether a path connects two values in a relation.",
  ],
  len: ["len(collection)", "Number of elements in a collection."],
  min: ["min(values)  ·  min(a, b)", "Return the smallest value."],
  max: ["max(values)  ·  max(a, b)", "Return the largest value."],
  abs: ["abs(number)", "Absolute value."],
  first: ["first(items)", "First item in a list."],
  last: ["last(items)", "Last item in a list."],
  rest: ["rest(items)", "Return the list without the first item."],
  append: ["append(items, item)", "Add an item to the end of a list."],
  keys: ["keys(mapping)", "The keys of a map."],
  values: ["values(mapping)", "The values of a map."],
};
const encode = new TextEncoder();
function source(ctx: CompletionContext): CompletionResult | null {
  const { state, pos, explicit } = ctx;
  if (!state.selection.main.empty) return null;
  const line = state.doc.lineAt(pos);
  const before = line.text.slice(0, pos - line.from);
  const fragment = before.match(/[A-Za-z_]\w*$/)?.[0] ?? "";
  if (
    !explicit &&
    !fragment &&
    !/(?:[^.]\.|(?:==|!=|=)\s*|:\s*|\b(?:when|assert|send|receive|on|from|always|possible|eventually|in)\s+)$/.test(
      before,
    )
  )
    return null;
  const from = pos - fragment.length;
  const tail = required(
    line.text.slice(pos - line.from).match(/^\w*/),
    "line.text.slice(pos - line.from).match(/^\\w*/)",
  )[0];
  const to = pos + tail.length;
  const text = state.doc.toString();
  const start = encode.encode(text.slice(0, from)).length;
  const data: unknown = JSON.parse(completions(text, start, start + to - from));
  if (!v.is(candidates, data)) return null;
  const options: Completion[] = [];
  for (const [label, kind, type, n, preferred] of data.symbols) {
    const category = names[kind] || kind;
    if (kind === "builtin") {
      const [signature, body] = builtins[label] ?? [
        label + "(…)",
        "Qedo built-in function.",
      ];
      options.push({
        label,
        type: kind,
        detail: category,
        info: documentation("Built-in function", signature, body),
      });
      continue;
    }
    const head =
      n > 0 && n <= state.doc.lines ? state.doc.line(n).text.trim() : "";
    const signature = head.replace(/\s+#.*$/, "");
    const comments = [];
    for (let i = n - 1; i >= 1 && comments.length < 3; i--) {
      const match = state.doc
        .line(i)
        .text.trim()
        .match(/^#\s?(.*)/);
      if (!match) break;
      comments.unshift(match[1]);
    }
    options.push({
      label,
      type: kind,
      detail: type && type !== label ? type : category,
      boost: preferred
        ? kind === "state"
          ? 85
          : 52
        : kind === "local"
          ? 25
          : data.context === "member"
            ? 18
            : 3,
      info: documentation(
        category +
          (type && type !== label ? " · " + type : "") +
          (n ? "   ·   Line " + n : ""),
        signature || label,
        comments.join(" "),
      ),
    });
  }
  for (const label of data.keywords) {
    const template =
      !tail &&
      !line.text.slice(pos - line.from).trim() &&
      Object.hasOwn(templates, label) &&
      ["top", "actor", "statement", "process", "property"].includes(
        data.context,
      )
        ? templates[label]
        : null;
    if (template) {
      options.push(
        snippetCompletion(template, {
          label,
          type: "snippet",
          detail: "snippet",
          boost: 8,
          info: documentation(
            help[label] ?? label,
            template
              .replace(/#\{(?:\d+:)?([^}]+)\}/g, "$1")
              .replaceAll("\t", "    "),
            "Tab to move between fields",
          ),
        }),
      );
    }
    options.push({
      label,
      type: "keyword",
      detail: label === "id" ? "member" : "keyword",
      boost: data.expected === "bool" ? 65 : 0,
      info: documentation(
        label,
        null,
        help[label] || "Qedo · " + data.context,
      ),
    });
  }
  if (!options.length) return null;
  return { from, to, options, validFor: /^\w*$/ };
}

export function suggestions(icon: T.Icon) {
  return [
    autocompletion({
      override: [source],
      activateOnTyping: true,
      activateOnTypingDelay: 110,
      interactionDelay: 25,
      maxRenderedOptions: 40,
      icons: false,
      addToOptions: [
        {
          position: 10,
          render(item) {
            const badge = document.createElement("span");
            badge.className = "suggestIcon";
            badge.innerHTML = icon(icons[item.type ?? ""] || "CodeXml");
            return badge;
          },
        },
      ],
    }),
    Prec.high(
      keymap.of([
        {
          key: "Tab",
          run: (view) =>
            !hasNextSnippetField(view.state) && acceptCompletion(view),
        },
      ]),
    ),
    EditorView.domEventHandlers({
      keydown(e, view) {
        if (e.altKey && !e.metaKey && !e.ctrlKey && e.code === "Slash") {
          e.preventDefault();
          return startCompletion(view);
        }
        return false;
      },
    }),
  ];
}
