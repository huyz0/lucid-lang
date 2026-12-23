// Edge cases of the small helpers: hints, step names, verdict phrases, text
// measuring and wrapping, and value printing.
import { describe, expect, it } from "vitest";
import { hintFor, shows } from "../src/hints";
import { stepName, traced } from "../src/rows";
import { measure, wrap } from "../src/text";
import { colourOf } from "../src/theme";
import type { Model, Result, Trace, Unit, ViewHint } from "../src/types";
import { rangeOf, show } from "../src/values";
import { verdictStyle } from "../src/verdict";

function model(view: ViewHint[] = [], units: Unit[] = [], results: Result[] = []): Model {
  return {
    name: "m",
    sweep: [],
    globals: [],
    monitors: [],
    actors: [],
    channels: [],
    units,
    properties: [],
    view,
    check: { states: 0, steps: 0, depth: 0, incomplete: [], error: null, notes: [], all_hold: true, fired: [], results, graph: null },
  };
}

const view = (targets: string[], widget: string[], options: Record<string, string> = {}, s: string | null = null): ViewHint => ({
  targets,
  widget,
  options,
  show: s,
});

const trace = (steps: number, loop: number | null = null, failure: string | null = null): Trace => ({
  loop_start: loop,
  failure,
  steps: Array.from({ length: steps }, () => ({
    unit: null,
    text: "",
    events: [],
    state: { globals: {}, monitors: {}, actors: [], channels: [] },
  })),
});

const result = (verdict: Result["verdict"], t: Trace | null, reason: string | null = null): Result => ({
  name: "p",
  binding: "",
  verdict,
  reason,
  trace: t,
});

describe("hints", () => {
  it("finds a hint by name, by actor, and skips show lines", () => {
    const m = model([
      view(["x"], ["number"], {}, "x + 1"),
      view(["Phil"], ["chips", "colours"], { a: "#111" }),
      view(["Phil [1] . state"], ["bars"]),
      view(["y", "Phil.hungry"], ["oddity"]),
      view(["z"], []),
    ]);
    expect(hintFor(m, "x")).toBeNull();
    expect(hintFor(m, "Phil")).toEqual({ widget: "chip", colours: { a: "#111" } });
    expect(hintFor(m, "Phil.left")).toEqual({ widget: "chip", colours: { a: "#111" } });
    expect(hintFor(m, "Phil[1].state")).toEqual({ widget: "bar", colours: {} });
    // The colours of the actor stay when a rule for the variable gives a shape.
    expect(hintFor(m, "Phil.hungry")).toEqual({ widget: "oddity", colours: { a: "#111" } });
    expect(hintFor(m, "z")).toEqual({ widget: "", colours: {} });
    expect(hintFor(m, "nobody")).toBeNull();
    expect(hintFor(m, "Nobody.x")).toBeNull();
    // The name of an actor of a module has a dot.
    const module = model([view(["Lock.User"], ["bar"])]);
    expect(hintFor(module, "Lock.User.tries")).toEqual({ widget: "bar", colours: {} });
    // A name without a dot does not match its first part as an actor.
    expect(hintFor(model([view(["P"], ["chip"])]), "Px")).toBeNull();
    // An exact hint before an actor hint is kept; a later exact one wins.
    const order = model([view(["A.v"], ["bar"]), view(["A"], ["chip"])]);
    expect(hintFor(order, "A.v")?.widget).toBe("bar");
    const later = model([view(["A"], ["chip"]), view(["A.v"], ["bar"])]);
    expect(hintFor(later, "A.v")?.widget).toBe("bar");
    expect(shows(m)).toEqual([{ name: "x", expr: "x + 1" }]);
  });

  it("keeps the last colours and the last shape of a name", () => {
    const m = model([
      view(["x"], ["chip", "colours"], { a: "red" }),
      view(["x"], ["bar"]),
      view(["x"], ["state", "colours"], { a: "#0f0", b: "nonsense" }),
    ]);
    expect(hintFor(m, "x")).toEqual({ widget: "bar", colours: { a: "#0f0" } });
    const options = model([view(["x"], ["bar"], { a: "#0f0" })]);
    expect(hintFor(options, "x")).toEqual({ widget: "bar", colours: {} });
  });

  it("uses the colours of types, unless the name has its own", () => {
    const typed = (options: Record<string, string>, ...types: string[]) => ({ ...view(["T"], ["colours"], options), types });
    const m = model([
      view(["y"], ["state", "colours"], { a: "blue" }),
      view(["P"], ["colours"], { a: "slate" }),
      typed({ a: "green", c: "red" }, "{a, b, c}"),
      typed({ a: "red", b: "blue", 1: "red" }, "{x}", "{a, b, c}"),
      typed({ x: "green" }, "{x}"),
    ]);
    const own = { a: "#cf222e", b: "#0969da", x: "#1a7f37" };
    expect(hintFor(m, "anything")).toEqual({ widget: "", colours: own });
    // Value by value: the variable or actor names a colour for `a` only.
    expect(hintFor(m, "y")).toEqual({ widget: "", colours: { ...own, a: "#0969da" } });
    expect(hintFor(m, "P.x")).toEqual({ widget: "", colours: { ...own, a: "#656d76" } });
    // A type gives colours, never a shape.
    const chips = model([{ ...typed({ a: "red" }, "{a}"), widget: ["chip", "colours"] }]);
    expect(hintFor(chips, "z")).toEqual({ widget: "", colours: { a: "#cf222e" } });
  });

  it("takes chips from a colour rule only where no other rule gives a shape", () => {
    const grid = view(["x"], ["grid"]);
    const chips = view(["x"], ["chip", "colours"], { 1: "red" });
    const want = { widget: "grid", colours: { 1: "#cf222e" } };
    expect(hintFor(model([grid, chips]), "x")).toEqual(want);
    expect(hintFor(model([chips, grid]), "x")).toEqual(want);
    expect(hintFor(model([chips]), "x")?.widget).toBe("chip");
    // The shape of an actor does not replace that of its variable.
    const ring = view(["P"], ["ring"]);
    expect(hintFor(model([ring, view(["P.x"], ["chip", "colours"], { 1: "red" })]), "P.x")).toEqual({ ...want, widget: "chip" });
    expect(hintFor(model([ring, view(["P.x"], ["state", "colours"], { 1: "red" })]), "P.x")).toEqual({ ...want, widget: "ring" });
  });

  it("has no colours for names that every object has", () => {
    expect(hintFor(model([view(["x"], ["bar"])]), "x")!.colours.constructor).toBeUndefined();
  });

  it("reads the direction of arrows", () => {
    const words = (...w: string[]) => hintFor(model([view(["x"], w)]), "x");
    expect(words("edges")).toEqual({ widget: "edges", colours: {} });
    expect(words("edges", "from", "key", "to", "value")).toEqual({ widget: "edges", colours: {} });
    expect(words("edges", "from", "value", "to", "key")).toEqual({ widget: "edges", colours: {}, reverse: true });
    expect(words("bar", "from", "value")).toEqual({ widget: "bar", colours: {} });
    const last = model([view(["x"], ["edges", "from", "value", "to", "key"]), view(["x"], ["bar"])]);
    expect(hintFor(last, "x")).toEqual({ widget: "bar", colours: {} });
  });

  it("knows colour names and hex colours only", () => {
    expect(colourOf("amber")).toBe("#e0a30c");
    expect(colourOf("#Ab1")).toBe("#Ab1");
    expect(colourOf("#a1b2c3")).toBe("#a1b2c3");
    for (const bad of ["", "#ab", "#abcd", "x#abc", "#abcx", "toString", "purple"]) {
      expect(colourOf(bad)).toBeNull();
    }
  });
});

describe("step names", () => {
  const u = (name: string, owner: string | null): Unit => ({ name, kind: "action", owner, fairness: "weak" });
  const m = model([], [u("Phil.eat", "Phil"), u("Phil step", "Phil"), u("Philosopher.eat", "Phil"), u("go", null), u("Phil", "Phil"), u("x.y", null)]);
  it("drops the copy", () => {
    expect([0, 1, 2, 3, 4, 5, null].map((i) => stepName(m, i))).toEqual(["eat", "step", "Philosopher.eat", "go", "Phil", "x.y", "stays here"]);
  });
  it("keeps only results with a trace", () => {
    const rs = [result("holds", null), result("fails", trace(0)), result("fails", trace(1))];
    expect(traced(model([], [], rs))).toEqual([rs[2]]);
  });
});

describe("verdicts", () => {
  it("words each verdict", () => {
    expect(verdictStyle(result("holds", null)).summary).toBe("holds");
    expect(verdictStyle(result("witnessed", trace(2))).summary).toBe("holds; reached in 1 step");
    expect(verdictStyle(result("witnessed", trace(3))).summary).toBe("holds; reached in 2 steps");
    expect(verdictStyle(result("witnessed", trace(0))).summary).toBe("holds; reached in 0 steps");
    expect(verdictStyle(result("fails", null)).summary).toBe("fails after 0 steps");
    expect(verdictStyle(result("fails", trace(1, null, "deadlock"))).summary).toBe("fails: deadlock");
    expect(verdictStyle(result("fails", trace(2, null, "deadlock"))).summary).toBe("fails after 1 step");
    expect(verdictStyle(result("fails", trace(3, 0))).summary).toBe("fails after 2 steps (repeats forever)");
    expect(verdictStyle(result("fails", trace(1, 0, "x"))).summary).toBe("fails: x");
    expect(verdictStyle(result("unknown", null, "too big")).summary).toBe("could not be checked: too big");
    expect(verdictStyle(result("unknown", null)).summary).toBe("could not be checked:");
  });
});

describe("text", () => {
  const sans = { kind: "sans" as const, size: 10 };
  it("measures characters outside ASCII as wide", () => {
    expect(measure("é", sans)).toBeCloseTo(6.24);
    expect(measure("\u007f", sans)).toBeCloseTo(6.24);
    expect(measure("\u001f", sans)).toBeCloseTo(6.24);
    expect(measure(" ", sans)).toBeLessThan(6);
    expect(measure("~", sans)).toBeLessThan(6.24);
  });
  it("wraps at runs of spaces", () => {
    expect(wrap("  aa \t bb\n\ncc  ", sans, 1000)).toEqual(["aa bb cc"]);
    expect(wrap("aa bb", sans, 15)).toEqual(["aa", "bb"]);
    expect(wrap("   ", sans, 100)).toEqual([]);
  });
});

describe("values", () => {
  it("prints booleans and reads ranges", () => {
    expect(show({ k: "bool", v: true })).toBe("true");
    expect(show({ k: "bool", v: false })).toBe("false");
    expect(rangeOf(" -10..20 ")).toEqual([-10, 20]);
    expect(rangeOf("0..10x")).toBeNull();
    expect(rangeOf("x0..10")).toBeNull();
    expect(rangeOf("0..")).toBeNull();
  });
});
