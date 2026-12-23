// Each kind of widget, with its size and its saved drawing, for values the
// example models do not reach: long and wrapping collections, maps, bars at
// and past their ends, and chips asked for on non-enum values.
import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import type { Hint } from "../src/hints";
import { colourFor, textOn, theme } from "../src/theme";
import type { Value } from "../src/types";
import { text, widget, type Widget } from "../src/widgets";

const int = (v: number): Value => ({ k: "int", v });
const en = (v: string): Value => ({ k: "enum", v });
const list = (...items: Value[]): Value => ({ k: "list", items });
const set = (...items: Value[]): Value => ({ k: "set", items });
const tuple = (...items: Value[]): Value => ({ k: "tuple", items });
const map = (...entries: [Value, Value][]): Value => ({ k: "map", entries });
const at = (r: number, c: number): Value => tuple(int(r), int(c));
const hint = (w: string, colours: Record<string, string> = {}): Hint => ({ widget: w, colours });

const draw = (w: Widget) =>
  renderToStaticMarkup(<svg>{w.draw(10, 20)}</svg>).replace(/></g, ">\n<");

interface Case {
  name: string;
  value: Value;
  type?: string | null;
  hint?: Hint | null;
  max?: number;
}

const CASES: Case[] = [
  { name: "enum with type", value: en("busy"), type: "{idle, busy}" },
  { name: "enum with colour", value: en("red"), hint: hint("chip", { red: "#d33" }) },
  { name: "bool true", value: { k: "bool", v: true } },
  { name: "bool false", value: { k: "bool", v: false } },
  { name: "chip on int", value: int(3), hint: hint("chip") },
  { name: "chip on list", value: list(int(1)), hint: hint("chip") },
  { name: "chip on set", value: set(int(1)), hint: hint("chip") },
  { name: "int plain", value: int(7), type: "0..9" },
  { name: "int bar", value: int(3), type: "0..10", hint: hint("bar") },
  { name: "int bar low", value: int(-5), type: "0..10", hint: hint("bar") },
  { name: "int bar high", value: int(50), type: "0..10", hint: hint("bar") },
  { name: "int bar flat", value: int(2), type: "2..2", hint: hint("bar") },
  { name: "int bar untyped", value: int(2), hint: hint("bar") },
  { name: "int bar not range", value: int(2), type: "int", hint: hint("bar") },
  { name: "empty list", value: list() },
  { name: "empty set", value: set() },
  { name: "empty tuple", value: tuple() },
  { name: "list", value: list(int(1), int(22), int(333)) },
  { name: "set", value: set(en("a"), en("b")), hint: hint("chips", { a: "#eee" }) },
  { name: "tuple", value: tuple(int(1), en("x")) },
  { name: "list as number", value: list(int(1)), hint: hint("number") },
  { name: "long list", value: list(...Array.from({ length: 11 }, (_, i) => int(i))) },
  { name: "exactly eight", value: list(...Array.from({ length: 8 }, (_, i) => int(i))) },
  { name: "wrapping list", value: list(...Array.from({ length: 6 }, (_, i) => int(1000 * i))), max: 80 },
  { name: "map", value: map([en("a"), int(1)], [en("bb"), list(int(1), int(2))]) },
  { name: "map wrapping", value: map([int(1), list(...Array.from({ length: 6 }, (_, i) => int(1000 * i)))]), max: 120 },
  { name: "empty map", value: map() },
  { name: "big map", value: map(...Array.from({ length: 9 }, (_, i): [Value, Value] => [int(i), int(i)])) },
  { name: "eight map", value: map(...Array.from({ length: 8 }, (_, i): [Value, Value] => [int(i), int(i)])) },
  { name: "none", value: { k: "none" } },
  { name: "grid of lists", value: list(list(en("a"), int(5)), list({ k: "none" }, en("b"))), hint: hint("grid", { a: "#eee", 5: "#111" }) },
  { name: "grid of maps", value: map([int(1), map([int(1), int(7)], [int(2), int(8)])], [int(2), map([int(1), int(9)])]), hint: hint("grid") },
  { name: "grid of pairs", value: map([at(1, 1), int(7)], [at(1, 2), int(8)], [at(2, 2), int(9)]), hint: hint("grid") },
  { name: "grid of maps with gaps", value: map([int(1), map([int(10), int(7)])], [int(2), map([int(2), int(8)], [int(10), int(9)])]), hint: hint("grid") },
  { name: "grid of pairs with gaps", value: map([tuple(int(1), en("c")), int(1)], [tuple(int(2), en("a")), int(2)], [tuple(int(2), en("b")), int(3)], [tuple(int(2), en("c")), int(4)]), hint: hint("grid") },
  { name: "grid of uneven lists", value: list(list(int(1)), list(), list(int(2), int(3))), hint: hint("grid") },
  { name: "grid of a flat list", value: list(int(1), int(2)), hint: hint("grid") },
  { name: "grid of nothing", value: list(), hint: hint("grid") },
  { name: "grid of empty lists", value: list(list()), hint: hint("grid") },
  { name: "grid of an int", value: int(1), hint: hint("grid") },
  { name: "edges", value: map([int(1), en("a")], [int(2), { k: "none" }], [int(3), en("a")]), hint: hint("edges", { 1: "#e0a30c" }) },
  { name: "edges back", value: map([int(1), en("a")]), hint: { ...hint("edges"), reverse: true } },
  { name: "edges to sets", value: map([en("a"), set(int(1), int(2), int(3))], [en("b"), list(int(3))]), hint: hint("edges") },
  { name: "edges with a long name", value: map([int(1), en("a_value_with_a_very_long_name")]), hint: hint("edges", { a_value_with_a_very_long_name: "#eac54f" }) },
  { name: "list with a long name", value: list(en("a_value_with_a_very_long_name")), hint: hint("list", { a_value_with_a_very_long_name: "#eac54f" }) },
  { name: "edges to none", value: map([en("a"), { k: "none" }]), hint: hint("edges") },
  { name: "edges of a list", value: list(int(1)), hint: hint("edges") },
  { name: "edges of an empty map", value: map(), hint: hint("edges") },
  { name: "long text", value: list(...Array.from({ length: 3 }, () => en("x".repeat(50)))), max: 100 },
];

describe("widgets", () => {
  for (const c of CASES) {
    it(c.name, async () => {
      const w = widget(c.value, c.type ?? null, c.hint ?? null, c.max);
      const slug = c.name.replace(/\s+/g, "-");
      await expect(`w=${w.w} h=${w.h}\n${draw(w)}\n`).toMatchFileSnapshot(`snapshots/widgets/${slug}.svg.txt`);
    });
  }

  it("sizes", () => {
    const row = 22;
    expect(widget(en("a"), null, null).h).toBe(row);
    expect(widget(int(3), "0..10", hint("bar")).w).toBeGreaterThan(120);
    // Eight items fit on one line; the ninth becomes a "+n" cell.
    const eight = widget(list(...Array.from({ length: 8 }, () => int(1))), null, null, 1000);
    const nine = widget(list(...Array.from({ length: 9 }, () => int(1))), null, null, 1000);
    expect(nine.w).toBe(eight.w + 34);
    expect(nine.h).toBe(row);
    // Wrapping adds lines but keeps within the width.
    const wrapped = widget(list(...Array.from({ length: 6 }, () => int(100000))), null, null, 100);
    expect(wrapped.h).toBeGreaterThan(row);
    expect(wrapped.w).toBeLessThanOrEqual(100);
    // A cell that alone is wider than the line still goes on the first line.
    const wide = widget(list(en("x".repeat(40))), null, null, 50);
    expect(wide.h).toBe(row);
    // A table is as tall as its rows and as wide as key column plus value column.
    const t = widget(map([int(1), int(2)], [int(3), list(...Array.from({ length: 6 }, () => int(100000)))]), null, null, 120);
    expect(t.h).toBeGreaterThan(2 * row);
    expect(t.w).toBeLessThanOrEqual(130);
    // A map with nine entries is shown as text.
    const big = widget(map(...Array.from({ length: 9 }, (_, i): [Value, Value] => [int(i), int(i)])), null, null);
    expect(big.h).toBe(row);
    expect(widget(map(), null, null).h).toBe(row);
  });

  it("falls back to the plain drawing above sixteen", () => {
    const numbers = (n: number) => Array.from({ length: n }, (_, i) => int(i));
    const arrows = (n: number) => widget(map(...numbers(n).map((k): [Value, Value] => [k, k])), null, hint("edges"));
    expect(arrows(16).h).toBe(16 * 22);
    expect(arrows(17).h).toBe(22);
    const wide = (n: number) => widget(list(list(...numbers(n))), null, hint("grid"));
    expect(wide(16).h).toBe(26);
    expect(wide(17).h).toBe(22);
    const tall = (n: number) => widget(list(...numbers(n).map((v) => list(v))), null, hint("grid"));
    expect(tall(16).h).toBe(16 * 22 + 4);
    expect(tall(17).h).toBe(22);
  });

  it("text", () => {
    const t = text("hello", 360, theme.fail);
    expect(renderToStaticMarkup(<svg>{t.draw(0, 0)}</svg>)).toContain(theme.fail);
    expect(text("hello").w).toBe(text("hello", 10000).w);
    expect(text("x".repeat(100), 60).w).toBeLessThanOrEqual(60);
  });
});

describe("theme", () => {
  it("colours enum values by position in their type", () => {
    expect(colourFor("a", "{a, b}")).not.toBe(colourFor("b", "{a, b}"));
    expect(colourFor("a", "{a, b}")).toBe(colourFor("x", "{x}"));
    expect(colourFor("i", "{a,b,c,d,e,f,g,h,i}")).toBe(colourFor("a", "{a}"));
    // Not in the type, or no braces: by hash, the same as with no type.
    expect(colourFor("zz", "{a, b}")).toBe(colourFor("zz"));
    expect(colourFor("b", "a, b")).toBe(colourFor("b"));
    expect(colourFor("b", "{a, b")).toBe(colourFor("b"));
    expect(colourFor("b", "a, b}")).toBe(colourFor("b"));
    expect(colourFor("ab")).not.toBe(colourFor("ba"));
    expect(colourFor("")).toBe("#0969da");
    expect(colourFor("a")).toBe("#1a7f37");
  });

  it("picks readable text", () => {
    expect(textOn("#ffffff")).toBe("#1f2328");
    expect(textOn("#fff")).toBe("#1f2328");
    expect(textOn("fff")).toBe("#1f2328");
    expect(textOn("#000")).toBe("#ffffff");
    expect(textOn("#0969da")).toBe("#ffffff");
    expect(textOn("#ff0000")).toBe("#ffffff");
    expect(textOn("#00ff00")).toBe("#ffffff");
    expect(textOn("#00ff40")).toBe("#1f2328");
    expect(textOn("#0000ff")).toBe("#ffffff");
    expect(textOn("#969696")).toBe("#ffffff");
    expect(textOn("#979797")).toBe("#1f2328");
    expect(textOn("#ffff")).toBe("#ffffff");
    expect(textOn("#gggggg")).toBe("#ffffff");
    expect(textOn("red")).toBe("#ffffff");
  });
});
