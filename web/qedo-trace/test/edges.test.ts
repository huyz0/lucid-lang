// Edge cases of the test-file reader, the runner and value comparison.
import { Tracer, parseTests, runTest, runTests, same, sinks, toJson, who, arg, type Adapter, type Step } from "../src/index";

const single = (steps: unknown[], extra: object = {}) =>
  parseTests(JSON.stringify({ qedo_tests: 1, tests: [{ name: "t", steps }], ...extra }));

/** An adapter that refuses every step and reports a fixed state. */
const refusing = (state: Record<string, unknown>): Adapter => ({
  reset() {},
  run() {
    throw new Error("no");
  },
  observe: () => state,
});

describe("parseTests", () => {
  it("reports JSON syntax errors as a bad test file", () => {
    expect(() => parseTests("{")).toThrow(/^not a test file: (?!`qedo_tests`)/);
    expect(() => parseTests("null")).toThrow("not a test file: `qedo_tests` must be 1");
  });

  it("keeps only fields of the right type", () => {
    const f = single(
      [
        { init: true, state: {} },
        { step: 5, actor: 7, state: {} },
        { step: "S", actor: "C", id: 1, open: true, state: {} },
        { step: "S", state: {} },
      ],
      { model: 3 },
    );
    expect(f.model).toBe("");
    const [, a, b, c] = f.tests[0].steps;
    expect(a.step).toBeUndefined();
    expect(a.actor).toBeUndefined();
    expect(b.step).toBe("S");
    expect(b.actor).toBe("C");
    expect(b.open).toBe(true);
    expect(c.open).toBe(false);
    expect(single([{ init: true, state: {} }], { model: "M" }).model).toBe("M");
  });
});

describe("who", () => {
  it("needs an actor", () => {
    expect(who({ id: 1 } as Step)).toBeUndefined();
  });

  it("writes ids as JSON", () => {
    expect(who({ actor: "C", id: [1, 2] } as Step)).toBe("C[[1,2]]");
    expect(who({ actor: "C", id: "k" } as Step)).toBe("C[k]");
  });
});

describe("runTest", () => {
  it("names a step without a name or actor by its number only", async () => {
    const f = single([{ init: true, state: {} }, { state: {} }]);
    expect(await runTest(f, f.tests[0], refusing({}))).toBe("step 1 (): the code refused it: no");
  });

  it("records a step without a name or actor", async () => {
    const f = single([{ init: true, state: {} }, { state: {} }]);
    const log = sinks.memory();
    const adapter: Adapter = { reset() {}, run() {}, observe: () => ({}) };
    expect(await runTest(f, f.tests[0], adapter, { record: () => new Tracer(log) })).toBeUndefined();
    expect(log.events[1]).toStrictEqual({ step: "", seq: 1 });
  });

  it("leaves failure out of passing results", async () => {
    const f = single([{ init: true, state: {} }]);
    const report = await runTests(f, () => refusing({}));
    expect(report.results).toStrictEqual([{ name: "t" }]);
  });
});

describe("same", () => {
  it("compares every entry of a map", () => {
    const map = { map: ["int", "int"] };
    expect(same(map, { 1: 1, 2: 2 }, { 1: 1, 2: 3 })).toBe(false);
    expect(same(map, { 1: 1 }, { 1: 2 })).toBe(false);
  });

  it("treats null in an optional as its own value", () => {
    expect(same({ optional: "int" }, null, 1)).toBe(false);
    expect(same({ optional: "int" }, 1, null)).toBe(false);
    expect(same({ optional: "int" }, null, null)).toBe(true);
  });

  it("does not mix arrays, objects and scalars", () => {
    expect(same(undefined, [], "")).toBe(false);
    expect(same(undefined, {}, null)).toBe(false);
    expect(same(undefined, {}, { x: 1 })).toBe(false);
  });
});

describe("toJson", () => {
  it("writes undefined as null", () => {
    expect(toJson(undefined)).toBeNull();
  });
});

describe("Tracer", () => {
  it("adds run only when given", () => {
    const log = sinks.memory();
    new Tracer(log).init().emit();
    expect("run" in log.events[0]).toBe(false);
  });
});

describe("arguments", () => {
  const steps = [
    { init: true },
    { step: "take", actor: "C", id: 1, args: { n: 2, who: "ana" } },
    { step: "put" },
    { step: "add", args: 3 },
  ];
  const file = parseTests(JSON.stringify({ qedo_tests: 1, tests: [{ name: "t", steps }] }));
  const [, take, put, add] = file.tests[0].steps;

  it("are read by name", () => {
    expect(arg(take, "n")).toBe(2);
    expect(arg(take, "who")).toBe("ana");
    for (const step of [put, add]) {
      expect(step).not.toHaveProperty("args");
      expect(() => arg(step, "n")).toThrow(
        "the test has no argument `n`; write the tests again with `qedo tests`",
      );
    }
    expect(() => arg(take, "toString")).toThrow("no argument `toString`");
  });

  it("are in the message of a failure", async () => {
    const adapter = { reset() {}, observe: () => ({}), run: (s: Step) => { throw new Error(`no ${s.step}`); } };
    const r = await runTests(file, () => adapter);
    expect(r.results[0].failure).toBe("step 1 (C[1] take(n: 2, who: ana)): the code refused it: no take");
    const rest = { ...file, tests: [{ name: "t", steps: [steps[0] as Step, put] }] };
    expect((await runTests(rest, () => adapter)).results[0].failure).toBe("step 1 (put): the code refused it: no put");
  });
});

describe("numbers that JavaScript cannot hold exactly", () => {
  const parse = (step: string) => () => parseTests(`{"qedo_tests":1,"tests":[{"steps":[{"init":true},${step}]}]}`);

  it("are refused wherever they are", () => {
    for (const step of [
      '{"step":"a","id":9007199254740992}',
      '{"step":"a","args":{"n":-9007199254740993}}',
      '{"step":"a","state":{"a":1,"b":[{"c":2},{"c":9007199254740993}]}}',
    ]) {
      expect(parse(step), step).toThrow(/^a test has a number of about -?900719925474099\d, but JavaScript .* up to 2\^53 - 1/);
    }
  });

  it("are not found among smaller ones", () => {
    const step = '{"step":"a","id":9007199254740991,"args":{"n":-9007199254740991},"state":{"a":["x",true,null]}}';
    expect(parse(step)).not.toThrow();
  });
});

it("writes large keys of a Map exactly", () => {
  const map = new Map([
    [9007199254740992n, 1],
    [9007199254740993n, 2],
  ]);
  expect(toJson(map)).toEqual({ "9007199254740992": 1, "9007199254740993": 2 });
});
