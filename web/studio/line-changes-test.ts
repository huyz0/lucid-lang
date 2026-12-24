import assert from "node:assert/strict";
import { ChangeSet, Text } from "@codemirror/state";
import { lineChanges } from "./line-changes.ts";

// The same numbers in every run.
let seed = 1;
const random = (below: number) => {
  seed = (seed * 48271) % 2147483647;
  return seed % below;
};
const lines = ["", "    a = 1", "    a = 2", "    b = 1", "then", "x"];
const some = () =>
  Array.from({ length: 1 + random(7) }, () => lines[random(lines.length)]).join(
    "\n",
  );
for (let i = 0; i < 20000; i++) {
  const [old, text] = [some(), some()];
  const changes = ChangeSet.of(lineChanges(old, text), old.length);
  const doc = Text.of(old.split("\n"));
  const changed = changes.apply(doc);
  assert.equal(changed.toString(), text, JSON.stringify([old, text]));
  assert.equal(changes.invert(doc).apply(changed).toString(), old);
}
assert.deepEqual(lineChanges("a\n  b\nc\nd", "x\n  b\n  new\nc\nd"), [
  { from: 0, to: 1, insert: "x" },
  { from: 6, to: 6, insert: "  new\n" },
]);
assert.deepEqual(lineChanges("a\nb", "a"), [{ from: 1, to: 3, insert: "" }]);
// Texts that are too long to compare every pair of lines.
const long = "a\n".repeat(1500) + "x";
const other = "b\n".repeat(1500) + "x";
const all = ChangeSet.of(lineChanges(long, other), long.length);
assert.equal(all.apply(Text.of(long.split("\n"))).toString(), other);
console.log("Line changes passed");
