import { readCheck } from "./checker-data.ts";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { EditorState } from "@codemirror/state";
import { problems, setProblems } from "./diagnostics.ts";
import { initSync, check } from "./pkg/lucid_wasm_viz.js";

initSync({
  module: readFileSync(
    new URL("./pkg/lucid_wasm_viz_bg.wasm", import.meta.url),
  ),
});
function suggestions(source: string) {
  const data = readCheck(check(source));
  const items = data.errors ?? data.models[0]?.warnings;
  assert.ok(items, "Expected diagnostics for " + source);
  const state = EditorState.create({
    doc: source,
    extensions: [problems],
  }).update({ effects: setProblems.of(items) }).state;
  return state.field(problems).items.flatMap((d) => d.fixes);
}
for (const [source, expected] of [
  ["var x: bool = True", "var x: bool = true"],
  ["var x: bool = (true # comment", "var x: bool = (true) # comment"],
  ["var x: bool = true && false", "var x: bool = true and false"],
  ["var x: bool = false||true", "var x: bool = false or true"],
  ["var x: bool = !true", "var x: bool = not true"],
  ["var x: 0..3 = 5%3", "var x: 0..3 = 5 mod 3"],
  ["var x: bool = true;", "var x: bool = true"],
  ["var x: 5..1 = 5", "var x: 1..5 = 5"],
  ["action A:\n\twhen true", "action A:\n    when true"],
  ["action A # comment\n    when true", "action A: # comment\n    when true"],
  [
    "actor A (may pause):\n    process:\n        stop",
    "actor A:\n    process:\n        stop",
  ],
  ["check:\n    memory approximate", "check:\n    memory exact"],
  ["check:\n    engine fancy", "check:\n    engine explore"],
  ["check:\n    strategy other", "check:\n    strategy random"],
  [
    'var ready: bool = true\nexpect "🚦": always reedy',
    'var ready: bool = true\nexpect "🚦": always ready',
  ],
  [
    'var x: bool = true\nexpect "X": always x = true',
    'var x: bool = true\nexpect "X": always x == true',
  ],
] as const) {
  const [edit] = suggestions(source);
  assert.ok(edit, source);
  const updated =
    source.slice(0, edit.from) + edit.insert + source.slice(edit.to);
  assert.equal(updated, expected);
  const data = readCheck(check(updated));
  assert.deepEqual(data.errors ?? data.models[0]?.warnings, [], updated);
}
assert.deepEqual(suggestions('expect "unknown": always missing'), []);
console.log("Quick fix rules passed");
