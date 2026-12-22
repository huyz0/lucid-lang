// Sequence diagrams of made-up traces that reach every kind of message: self
// messages, losses by the environment and by a crash, duplicates, messages to
// or from copies that have no lane, and messages still queued at the end.
import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { ENVIRONMENT, messages, SequenceDiagram } from "../src/SequenceDiagram";
import type { Event, Model, State, Trace, TraceStep, Unit, Value } from "../src/types";

const en = (v: string): Value => ({ k: "enum", v });

function model(units: Unit[]): Model {
  return {
    name: "made_up",
    sweep: [],
    globals: [],
    monitors: [],
    actors: [
      { name: "A", copies: ["A"], pool: false, may_crash: false, vars: [], process: null },
      { name: "B", copies: ["B"], pool: false, may_crash: true, vars: [], process: null },
    ],
    channels: [],
    units,
    properties: [],
    view: [],
    check: { states: 1, steps: 1, depth: 1, incomplete: [], error: null, notes: [], all_hold: true, fired: [], results: [], graph: null },
  };
}

const unit = (name: string, kind: Unit["kind"], owner: string | null): Unit => ({ name, kind, owner, fairness: "weak" });

function state(queue: string[], aAt: string | null = null, aDone = false): State {
  return {
    globals: {},
    monitors: {},
    actors: [
      { copy: "A", actor: 0, vars: {}, at: aAt, done: aDone, alive: true, crashed: false },
      { copy: "B", actor: 1, vars: {}, at: null, done: false, alive: true, crashed: false },
    ],
    channels: [{ name: "net", channel: "net", messages: queue.map(en) }],
  };
}

const step = (u: number | null, text: string, events: Event[], s: State): TraceStep => ({ unit: u, text, events, state: s });
const send = (who: string | null, m: string): Event => ({ kind: "send", who, msg: en(m) });
const recv = (who: string | null, m: string): Event => ({ kind: "receive", who, msg: en(m) });

const UNITS = [
  unit("A.go", "action", "A"),
  unit("B.get", "handler", "B"),
  unit("lose net", "lose", null),
  unit("duplicate net", "duplicate", null),
  unit("poke", "action", null),
  unit("A", "process", "A"),
  unit("crash B", "crash", "B"),
  unit("restart B", "restart", "B"),
  unit("tick", "tick", null),
];

const busy: Trace = {
  loop_start: 2,
  failure: "the queue never empties",
  steps: [
    step(null, "start", [], state([])),
    step(0, "A.go", [send("A", "m1"), send("A", "m2"), send("A", "self")], state(["m1", "m2", "self"])),
    step(2, "lose net", [], state(["m2", "self"])),
    step(3, "duplicate net", [], state(["m2", "m2", "self"])),
    step(1, "B.get", [recv("B", "m2"), send(null, "late")], state(["m2", "self", "late"])),
    step(5, "A: work", [{ kind: "step", who: "A", name: "work" }, recv(null, "self"), send("A", "end")], state(["m2", "late", "end"], "wait")),
    step(2, "lose net", [], state(["late", "end"], "wait")),
    step(6, "crash B", [], state(["end"], "wait")),
    step(7, "restart B", [], state(["end"], null, true)),
    step(8, "tick", [], state(["end"], null, true)),
    step(4, "poke", [send("Ghost", "boo"), recv("Ghost", "end")], state(["boo"], null, true)),
    step(5, "A", [], state(["boo"], null, true)),
    step(null, "stutter", [], state(["boo"], null, true)),
  ],
};

describe("sequence diagrams of made-up traces", () => {
  const m = model(UNITS);

  it("pairs every message", () => {
    expect(messages(m, busy)).toEqual([
      { msg: en("m1"), from: "A", sent: 1, to: null, ended: 2, fate: "lost" },
      { msg: en("m2"), from: "A", sent: 1, to: "B", ended: 4, fate: "received" },
      { msg: en("self"), from: "A", sent: 1, to: "A", ended: 5, fate: "received" },
      { msg: en("m2"), from: ENVIRONMENT, sent: 3, to: null, ended: 6, fate: "lost" },
      { msg: en("late"), from: "B", sent: 4, to: null, ended: 7, fate: "lost" },
      { msg: en("end"), from: "A", sent: 5, to: "Ghost", ended: 10, fate: "received" },
      { msg: en("boo"), from: "Ghost", sent: 10, to: null, ended: null, fate: "in flight" },
    ]);
  });

  it("does not lose a message sent in the same step", () => {
    const t: Trace = {
      loop_start: null,
      failure: null,
      steps: [step(null, "start", [], state(["x"])), step(2, "lose net", [send("A", "x")], state(["x"]))],
    };
    // One "x" was queued before and after: nothing lost, nothing added.
    expect(messages(m, t)).toEqual([{ msg: en("x"), from: "A", sent: 1, to: null, ended: null, fate: "in flight" }]);
    const gone: Trace = {
      loop_start: null,
      failure: null,
      steps: [step(null, "start", [], state(["x"])), step(2, "lose net", [send("A", "x")], state([]))],
    };
    // The queued "x" was not sent in this trace, so there is no arrow to end.
    expect(messages(m, gone)).toEqual([{ msg: en("x"), from: "A", sent: 1, to: null, ended: null, fate: "in flight" }]);
  });

  it("draws them", async () => {
    const svg = renderToStaticMarkup(<SequenceDiagram model={m} trace={busy} selected={5} onSelect={() => {}} />);
    expect(svg).toContain("m1: sent at step 1, lost at step 2");
    expect(svg).toContain("self: sent at step 1, received at step 5");
    expect(svg).toContain("end: sent at step 5, still queued at the end");
    expect(svg).not.toContain("boo:");
    expect(svg).toContain(">work<");
    expect(svg).toContain(">duplicate<");
    expect(svg).toContain(">nothing more happens<");
    expect(svg).toContain("steps 2 to 12 repeat forever");
    expect(svg).toContain("the queue never empties");
    await expect(svg.replace(/></g, ">\n<")).toMatchFileSnapshot("snapshots/sequence-made-up.svg");
  });

  it("has no environment lane when only actors act", async () => {
    const t: Trace = {
      loop_start: null,
      failure: null,
      steps: [
        step(null, "start", [], state([])),
        step(0, "A.go", [send("A", "m1")], state(["m1"])),
        step(6, "crash B", [], state([])),
        step(7, "restart B", [], state([])),
      ],
    };
    expect(messages(m, t)).toEqual([{ msg: en("m1"), from: "A", sent: 1, to: null, ended: 2, fate: "lost" }]);
    const svg = renderToStaticMarkup(<SequenceDiagram model={m} trace={t} />);
    expect(svg).not.toContain(ENVIRONMENT);
    expect(svg).not.toContain("cursor");
    expect(svg).toContain(">crash<");
    expect(svg).toContain(">restart<");
    await expect(svg.replace(/></g, ">\n<")).toMatchFileSnapshot("snapshots/sequence-no-environment.svg");
  });

  it("loses a message from the last lane towards the left", () => {
    const t: Trace = {
      loop_start: null,
      failure: null,
      steps: [step(null, "start", [], state([])), step(1, "B.get", [send("B", "x")], state(["x"])), step(6, "crash B", [], state([]))],
    };
    const svg = renderToStaticMarkup(<SequenceDiagram model={m} trace={t} />);
    const lanes = [...svg.matchAll(/d="M ([\d.]+) 80 V/g)].map((x) => Number(x[1]));
    expect(lanes).toHaveLength(2);
    const lane = lanes[1];
    const cross = /x: sent at step 1, lost at step 2<\/title><path d="M [\d.]+ [\d.]+ L ([\d.]+)/.exec(svg)!;
    expect(Number(cross[1])).toBeLessThan(lane);
  });

  it("adds an environment lane for a message from the environment alone", () => {
    const t: Trace = {
      loop_start: 0,
      failure: null,
      steps: [step(null, "start", [], state([])), step(0, "A.go", [send(ENVIRONMENT, "x")], state(["x"]))],
    };
    const svg = renderToStaticMarkup(<SequenceDiagram model={m} trace={t} />);
    expect(svg).toContain(`>${ENVIRONMENT}<`);
    expect(svg).toContain("steps 0 to 1 repeat forever");
    const to: Trace = {
      loop_start: null,
      failure: null,
      steps: [
        step(null, "start", [], state([])),
        step(0, "A.go", [send("A", "x")], state(["x"])),
        step(1, "B.get", [recv(ENVIRONMENT, "x")], state([])),
      ],
    };
    expect(renderToStaticMarkup(<SequenceDiagram model={m} trace={to} />)).toContain(`>${ENVIRONMENT}<`);
  });

  it("names long steps and lanes within the lane", () => {
    const long = model([unit("A.".concat("x".repeat(80)), "action", "A")]);
    const t: Trace = {
      loop_start: null,
      failure: null,
      steps: [step(null, "start", [], state([])), step(0, "long", [], state([]))],
    };
    const svg = renderToStaticMarkup(<SequenceDiagram model={long} trace={t} title={"T".repeat(200)} />);
    expect(svg).toContain("…");
    const one: Trace = { loop_start: null, failure: null, steps: [step(null, "start", [], state([]))] };
    expect(renderToStaticMarkup(<SequenceDiagram model={long} trace={one} />)).not.toContain("repeat forever");
  });
});
