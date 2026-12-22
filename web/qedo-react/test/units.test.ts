import { describe, expect, it } from "vitest";
import {
  changed,
  layoutProcess,
  measure,
  messages,
  position,
  rows,
  same,
  show,
  stateLabel,
  tracePath,
  truncate,
  verdictStyle,
  wrap,
  ENVIRONMENT,
} from "../src/index";
import { hintFor, shows } from "../src/hints";
import { rangeOf } from "../src/values";
import { colourFor, textOn, theme } from "../src/theme";
import { pickResult, FigureError } from "../src/figure";
import { resultLabel, stepName, traced } from "../src/rows";
import { edgeLabel } from "../src/StateGraphView";
import type { Model, Result, Value } from "../src/types";
import { fixture, fixtures } from "./fixtures";

const model = (name: string, i = 0): Model => fixture(name).models[i];

describe("text", () => {
  it("measures monospace text by characters", () => {
    expect(measure("abcd", { kind: "mono", size: 10 })).toBeCloseTo(24);
    expect(measure("ééé", { kind: "mono", size: 10 })).toBeCloseTo(18);
  });
  it("measures sans text with Helvetica widths", () => {
    const i = measure("i", { kind: "sans", size: 100 });
    const w = measure("W", { kind: "sans", size: 100 });
    expect(w / i).toBeCloseTo(944 / 222);
    expect(measure("W", { kind: "sans", size: 100, bold: true })).toBeGreaterThan(w);
    expect(measure("中", { kind: "sans", size: 100 })).toBeCloseTo(measure("\u00e9", { kind: "sans", size: 100 }));
    expect(measure(" ", { kind: "sans", size: 1000 })).toBeCloseTo(278 * 1.04);
    expect(measure("~", { kind: "sans", size: 1000 })).toBeCloseTo(584 * 1.04);
  });
  it("truncates with an ellipsis only when needed", () => {
    const f = { kind: "mono", size: 10 } as const;
    expect(truncate("abcdef", f, 36)).toBe("abcdef");
    expect(truncate("abcdef", f, 30)).toBe("abcd…");
    expect(truncate("abcdef", f, 1)).toBe("…");
  });
  it("wraps at spaces", () => {
    const f = { kind: "mono", size: 10 } as const;
    expect(wrap("aa bb cc  dd", f, 30)).toEqual(["aa bb", "cc dd"]);
    expect(wrap("", f, 30)).toEqual([]);
    expect(wrap("abcdefghij", f, 30)).toEqual(["abcd…"]);
  });
});

describe("values", () => {
  it("prints every kind as the checker does", () => {
    const one: Value = { k: "int", v: 1 };
    expect(show({ k: "bool", v: true })).toBe("true");
    expect(show({ k: "bool", v: false })).toBe("false");
    expect(show({ k: "none" })).toBe("none");
    expect(show({ k: "enum", v: "red" })).toBe("red");
    expect(show({ k: "actor", v: "P[1]", actor: "P" })).toBe("P[1]");
    expect(show({ k: "variant", v: "D", fields: [{ name: "n", value: one }, { name: "", value: one }] })).toBe("D(n: 1, 1)");
    expect(show({ k: "tuple", items: [one] })).toBe("(1,)");
    expect(show({ k: "tuple", items: [one, one] })).toBe("(1, 1)");
    expect(show({ k: "record", fields: [{ name: "a", value: one }] })).toBe("{ a: 1 }");
    expect(show({ k: "set", items: [one, { k: "int", v: 2 }] })).toBe("{1, 2}");
    expect(show({ k: "list", items: [] })).toBe("[]");
    expect(show({ k: "map", entries: [[one, { k: "bool", v: false }]] })).toBe("{1: false}");
  });
  it("prints messages exactly as in the checker's step descriptions", () => {
    let checked = 0;
    for (const [, doc] of fixtures) {
      for (const m of doc.models) {
        for (const res of m.check.results) {
          for (const step of res.trace?.steps ?? []) {
            for (const ev of step.events) {
              if (ev.kind === "send" || ev.kind === "receive") {
                expect(step.text).toContain(show(ev.msg));
                checked++;
              }
            }
          }
        }
      }
    }
    expect(checked).toBeGreaterThan(20);
  });
  it("compares and reads ranges", () => {
    expect(same({ k: "int", v: 1 }, { k: "int", v: 1 })).toBe(true);
    expect(same({ k: "int", v: 1 }, { k: "int", v: 2 })).toBe(false);
    expect(rangeOf("0..100")).toEqual([0, 100]);
    expect(rangeOf(" -3..-1 ")).toEqual([-3, -1]);
    expect(rangeOf("set of 0..3")).toBeNull();
  });
});

describe("theme", () => {
  it("colours enum values by their place in the type", () => {
    const t = "{idle, waiting, served}";
    expect(colourFor("idle", t)).not.toBe(colourFor("waiting", t));
    expect(colourFor("waiting", t)).not.toBe(colourFor("served", t));
    expect(colourFor("idle", t)).toBe(colourFor("other", "{idle}"));
    expect(colourFor("x", null)).toBe(colourFor("x", "0..3"));
    expect(colourFor("x")).toMatch(/^#[0-9a-f]{6}$/);
  });
  it("picks readable text", () => {
    expect(textOn("#fff")).toBe("#1f2328");
    expect(textOn("#000000")).toBe("#ffffff");
    expect(textOn("#eb0")).toBe("#1f2328");
    expect(textOn("#d33")).toBe("#ffffff");
    expect(textOn("blue")).toBe("#ffffff");
  });
});

describe("hints", () => {
  it("finds widgets for names, actors and actor variables", () => {
    const m = model("crossing");
    expect(hintFor(m, "light")).toEqual({ widget: "chip", colours: { red: "#d33", yellow: "#eb0", green: "#2a2" } });
    expect(hintFor(m, "walking")).toEqual({ widget: "state", colours: { true: "blue" } });
    expect(hintFor(m, "unknown")).toBeNull();
    expect(shows(m)).toEqual([]);
    const t = model("transfer");
    expect(hintFor(t, "alice")?.widget).toBe("bar");
    expect(hintFor(t, "bob")?.widget).toBe("bar");
    expect(shows(t)).toEqual([{ name: "total", expr: "alice + bob" }]);
    const rr = model("request_reply");
    expect(hintFor(rr, "Client.state")?.widget).toBe("card");
    expect(hintFor(rr, "net")?.widget).toBe("queue");
    const odd = { ...rr, view: [{ targets: ["x"], widget: ["sparkle"], options: {}, show: null }, { targets: ["y"], widget: [], options: {}, show: null }] };
    expect(hintFor(odd, "x")?.widget).toBe("sparkle");
    expect(hintFor(odd, "y")?.widget).toBe("");
  });
});

describe("rows", () => {
  it("lists globals, monitors, positions, actor variables and channels", () => {
    const rr = model("request_reply");
    const s = traced(rr)[0].trace!.steps[0].state;
    const rs = rows(rr, s);
    expect(rs.map((r) => r.key)).toEqual([
      "a:Client[1]:state",
      "a:Client[2]:state",
      "a:Server:handled",
      "c:net",
      "c:back[Client[1]]",
      "c:back[Client[2]]",
    ]);
    expect(rs[3]).toMatchObject({ label: "net", group: "channel", text: "[]", hintName: "net" });
    expect(rs[0]).toMatchObject({ label: "Client[1].state", hintName: "Client.state", group: "actor" });
    const mon = model("monitors");
    const ms = rows(mon, mon.check.results.find((r) => r.trace)!.trace!.steps[0].state);
    expect(ms.find((r) => r.group === "monitor")).toMatchObject({ key: "m:open", label: "open (monitor)" });
    const tr = model("transfer");
    const ts = rows(tr, tr.check.results[0].trace!.steps[0].state);
    expect(ts.slice(0, 3).map((r) => [r.key, r.text])).toEqual([
      ["g:alice", "50"],
      ["g:bob", "50"],
      ["s:Transfer[1]", "start"],
    ]);
  });
  it("names positions", () => {
    const m = model("transfer");
    const base = { copy: "Transfer[1]", actor: 0, vars: {}, at: "write", done: false, alive: true, crashed: false };
    expect(position(m, base)).toBe("write");
    expect(position(m, { ...base, done: true })).toBe("done");
    expect(position(m, { ...base, alive: false })).toBe("not started");
    expect(position(m, { ...base, crashed: true })).toBe("crashed");
    expect(position(m, { ...base, at: null })).toBe("?");
    const rr = model("request_reply");
    expect(position(rr, { ...base, copy: "Server", actor: 1 })).toBeNull();
  });
  it("finds what changed", () => {
    const m = model("transfer");
    const t = m.check.results[0].trace!;
    expect([...changed(m, null, t.steps[0].state)]).toEqual([]);
    expect([...changed(m, t.steps[0].state, t.steps[1].state)].sort()).toEqual(["a:Transfer[1]:a", "s:Transfer[1]"]);
    expect([...changed(m, t.steps[3].state, t.steps[4].state)].sort()).toEqual(["g:alice", "g:bob", "s:Transfer[1]"]);
    const fewer = { ...t.steps[1].state, globals: {} };
    expect(changed(m, fewer, t.steps[1].state).has("g:alice")).toBe(true);
  });
  it("names steps and results", () => {
    const rr = model("request_reply");
    const unit = (name: string) => rr.units.findIndex((u) => u.name === name);
    expect(stepName(rr, null)).toBe("stays here");
    expect(stepName(rr, unit("Client[1].Ask"))).toBe("Ask");
    expect(stepName(rr, unit("Server.on Request"))).toBe("on Request");
    expect(stepName(rr, unit("lose a message from net"))).toBe("lose a message from net");
    const tr = model("transfer");
    expect(stepName(tr, 0)).toBe("process");
    expect(resultLabel("x", "")).toBe("x");
    expect(resultLabel("x", "c = C[1]")).toBe("x (for c = C[1])");
  });
});

describe("verdicts", () => {
  const base: Result = { name: "p", binding: "", verdict: "holds", reason: null, trace: null };
  const trace = (n: number, loop: number | null = null, failure: string | null = null) => ({
    loop_start: loop,
    failure,
    steps: Array.from({ length: n }, () => ({ unit: null, text: "", events: [], state: { globals: {}, monitors: {}, actors: [], channels: [] } })),
  });
  it("words each verdict", () => {
    expect(verdictStyle(base)).toMatchObject({ mark: "✓", colour: theme.pass, summary: "holds" });
    expect(verdictStyle({ ...base, verdict: "witnessed", trace: trace(2) }).summary).toBe("holds; reached in 1 step");
    expect(verdictStyle({ ...base, verdict: "fails", trace: trace(3) })).toMatchObject({ mark: "✗", colour: theme.fail, summary: "fails after 2 steps" });
    expect(verdictStyle({ ...base, verdict: "fails", trace: trace(3, 1) }).summary).toBe("fails after 2 steps (repeats forever)");
    expect(verdictStyle({ ...base, verdict: "fails", trace: trace(0, null, "nothing reaches it") }).summary).toBe("fails: nothing reaches it");
    expect(verdictStyle({ ...base, verdict: "fails", trace: trace(0) }).summary).toBe("fails after 0 steps");
    expect(verdictStyle({ ...base, verdict: "unknown", reason: "too big" })).toMatchObject({ mark: "?", summary: "could not be checked: too big" });
    expect(verdictStyle({ ...base, verdict: "unknown" }).summary).toBe("could not be checked:");
  });
});

describe("messages", () => {
  it("pairs sends with receives and finds lost messages", () => {
    const rr = model("request_reply");
    const fail = rr.check.results.find((r) => r.name === "every client is served")!;
    const ms = messages(rr, fail.trace!);
    expect(ms.map((m) => [show(m.msg), m.from, m.sent, m.to, m.ended, m.fate])).toEqual([
      ["Request(from: Client[1])", "Client[1]", 1, null, 3, "lost"],
      ["Request(from: Client[2])", "Client[2]", 2, "Server", 4, "received"],
      ["Reply(to: Client[2])", "Server", 4, "Client[2]", 5, "received"],
    ]);
  });
  it("leaves messages still queued in flight", () => {
    const m = model("monitors");
    const ms = messages(m, m.check.results.find((r) => r.trace)!.trace!);
    expect(ms.at(-1)?.fate).toBe("in flight");
    expect(ms.at(-1)?.ended).toBeNull();
  });
  it("gives duplicated messages an arrow from the environment", () => {
    const m = model("channel_options");
    const all = traced(m).flatMap((r) => messages(m, r.trace!));
    expect(all.some((x) => x.from === ENVIRONMENT)).toBe(true);
  });
});

describe("process layout", () => {
  it("stacks steps and routes other edges around", () => {
    const tr = model("transfer").actors[0].process!;
    const l = layoutProcess(tr);
    expect(l.nodes.map((n) => n.label)).toEqual(["start", "read_bob", "write"]);
    expect(l.nodes.map((n) => n.y)).toEqual([0, 38, 76]);
    expect(l.edges.map((e) => [e.from, e.to])).toEqual([
      [tr.steps[0].at, tr.steps[1].at],
      [tr.steps[1].at, tr.steps[2].at],
      [tr.steps[2].at, -1],
    ]);
    expect(l.done).not.toBeNull();
    expect(l.height).toBe(l.done!.y + l.done!.h);
    const pe = model("peterson").actors[0].process!;
    const lp = layoutProcess(pe);
    expect(lp.done).toBeNull();
    // leave → start loops back around the right side.
    const back = lp.edges.find((e) => e.to === pe.entry)!;
    expect(back.d).toMatch(/^M [\d.]+ [\d.]+ H [\d.]+ V [\d.]+ H [\d.]+$/);
    expect(lp.width).toBeGreaterThan(lp.nodes[0].w + 10);
    expect(lp.height).toBe(lp.nodes.at(-1)!.y + lp.nodes.at(-1)!.h);
  });
  it("routes early finishes around the left side", () => {
    const l = layoutProcess({
      entry: 0,
      steps: [
        { at: 0, label: "a", line: 1, next: [5, 9], done: true, progress: true },
        { at: 5, label: "b", line: 2, next: [], done: true, progress: false },
        { at: 7, label: "c", line: 3, next: [99], done: false, progress: false },
      ],
    });
    expect(l.nodes[0].x).toBeGreaterThan(0);
    expect(l.edges.filter((e) => e.to === -1)).toHaveLength(2);
    expect(l.edges.find((e) => e.from === 0 && e.to === -1)!.d).toContain(" H ");
    expect(l.edges.some((e) => e.to === 99 || e.to === 9)).toBe(false);
  });
});

describe("state graph helpers", () => {
  it("labels states and finds a trace's path", () => {
    const c = model("crossing");
    const g = c.check.graph!;
    expect(stateLabel(c, g.states[0], 0)).toBe("red, false");
    const p = model("peterson");
    expect(stateLabel(p, p.check.graph!.states[3], 3)).toBe("s3");
    const res = c.check.results[0];
    const path = tracePath(g, res.trace);
    expect(path).toHaveLength(3);
    expect(path[0]).toBe(g.init[0]);
    expect(path.every((i) => i >= 0)).toBe(true);
    expect(tracePath(g, null)).toEqual([]);
    expect(tracePath({ ...g, states: [] }, res.trace)).toEqual([-1, -1, -1]);
  });
  it("labels process edges with the copy and step", () => {
    const t = model("transfer");
    const g = t.check.graph!;
    const e = g.edges.find((x) => x.from === g.init[0])!;
    expect(edgeLabel(t, g, e)).toMatch(/^Transfer\[[12]\] start$/);
    const c = model("crossing");
    expect(edgeLabel(c, c.check.graph!, c.check.graph!.edges[0])).toMatch(/^[A-Z]/);
    const noAt = { ...g, states: g.states.map((s) => ({ ...s, actors: [] })) };
    expect(edgeLabel(t, noAt, e)).toMatch(/step$/);
  });
});

describe("pickResult", () => {
  it("prefers a named result, then the first failure, then any trace", () => {
    const rr = model("request_reply");
    expect(pickResult(rr)?.name).toBe("every client is served");
    expect(pickResult(rr, "both are served")?.name).toBe("scenario: both are served");
    expect(pickResult(rr, "no deadlock")?.name).toBe("no deadlock");
    expect(() => pickResult(rr, "nope")).toThrow(FigureError);
    expect(() => pickResult(rr, "nope")).toThrow(/no property named "nope"; the model has "every client is served"/);
    const ch = model("chang_roberts");
    expect(pickResult(ch)).toBeNull();
    const pools = model("pools");
    expect(pickResult(pools)?.verdict).toBe("witnessed");
  });
});
