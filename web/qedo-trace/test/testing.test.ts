import { existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { Tracer, forEachTest, parseTests, runTests, same, sinks, who, type Adapter, type Step } from "../src/index";

const file = parseTests(
  JSON.stringify({
    qedo_tests: 1,
    model: "Counter",
    types: { n: "int", s: { set: "int" } },
    tests: [
      { name: "up", steps: [{ init: true, state: { n: 0, s: [] } }, { step: "Up", state: { n: 1, s: [1] } }] },
      { name: "twice", steps: [{ init: true, state: { n: 0, s: [] } }, { step: "Up", actor: "C", id: 1, state: { n: 1, s: [1] } }, { step: "Up", actor: "C", id: 2, state: { n: 2, s: [2, 1] } }] },
    ],
  }),
);

class Counter implements Adapter {
  n = 0;
  s = new Set<number>();
  constructor(private readonly step = 1) {}
  reset(init: Step) {
    this.n = init.state.n as number;
  }
  async run(step: Step) {
    if (step.step !== "Up") throw new Error("unknown step");
    this.n += this.step;
    this.s.add(this.n);
  }
  observe() {
    return { n: this.n, s: this.s };
  }
}

describe("parseTests", () => {
  it("reads a test file", () => {
    expect(file.model).toBe("Counter");
    expect(file.tests[1].steps[1]).toEqual({ init: false, step: "Up", actor: "C", id: 1, state: { n: 1, s: [1] }, open: false });
    const bare = parseTests('{"qedo_tests":1,"tests":[{"steps":[{"init":true,"open":true,"state":3}]}]}');
    expect(bare).toEqual({ model: "", types: {}, tests: [{ name: "test", steps: [{ init: true, step: undefined, actor: undefined, id: undefined, state: {}, open: true }] }] });
  });

  it("rejects other files", () => {
    for (const [text, msg] of [
      ["x", "not a test file: "],
      ["[]", "`qedo_tests` must be 1"],
      ['{"qedo_tests":2}', "`qedo_tests` must be 1"],
      ['{"qedo_tests":1}', "no `tests`"],
      ['{"qedo_tests":1,"tests":[1]}', "a test needs `steps`"],
      ['{"qedo_tests":1,"tests":[{}]}', "a test needs `steps`"],
      ['{"qedo_tests":1,"tests":[{"steps":[1]}]}', "a step must be an object"],
      ['{"qedo_tests":1,"tests":[{"steps":[]}]}', "must start with its initial state"],
      ['{"qedo_tests":1,"tests":[{"steps":[{"step":"a"}]}]}', "must start with its initial state"],
    ]) {
      expect(() => parseTests(text), text).toThrow(msg);
    }
  });
});

describe("runTests", () => {
  it("passes a correct implementation", async () => {
    const r = await runTests(file, () => new Counter());
    expect(r).toEqual({ results: [{ name: "up" }, { name: "twice" }], passed: true, summary: "2 of 2 tests passed\n" });
  });

  it("reports the first difference", async () => {
    const r = await runTests(file, () => new Counter(2));
    expect(r.passed).toBe(false);
    expect(r.summary).toBe("0 of 2 tests passed\n  ✗ up: step 1 (Up): expected n = 1, the code has 2\n  ✗ twice: step 1 (C[1] Up): expected n = 1, the code has 2\n");
  });

  it("reports refusals, unknown variables and open steps", async () => {
    const refusing: Adapter = { reset() {}, run() { throw "no"; }, observe: () => ({}) };
    expect((await runTests(file, () => refusing)).results[0].failure).toBe("step 1 (Up): the code refused it: no");
    const throwing: Adapter = { reset() {}, run() { throw new Error("broken"); }, observe: () => ({}) };
    expect((await runTests(file, () => throwing)).results[0].failure).toBe("step 1 (Up): the code refused it: broken");
    const extra: Adapter = { reset() {}, run() {}, observe: () => ({ m: 1 }) };
    expect((await runTests(file, () => extra)).results[0].failure).toBe("initial state: the code reports `m`, which the model does not have");
    const open = parseTests('{"qedo_tests":1,"tests":[{"name":"t","steps":[{"init":true,"state":{"b":false}},{"step":"Pick","open":true,"state":{"b":true}}]}]}');
    const stuck: Adapter = { reset() {}, run() {}, observe: () => ({ b: false }) };
    expect((await runTests(open, () => stuck)).summary).toBe(
      "0 of 1 tests passed\n  ✗ t: step 1 (Pick): expected b = true, the code has false (the model allows other outcomes here; make the code take this one)\n",
    );
    const nameless = parseTests('{"qedo_tests":1,"tests":[{"name":"t","steps":[{"init":true,"state":{}},{"state":{}}]}]}');
    expect((await runTests(nameless, () => refusing)).results[0].failure).toBe("step 1 (): the code refused it: no");
  });

  it("records observed states as step events", async () => {
    const log = sinks.memory();
    await runTests(file, () => new Counter(), { record: (name) => new Tracer(log, { run: name }) });
    expect(log.events.map((e) => [e.run, e.step ?? "init", e.actor ?? null, e.id ?? null])).toEqual([
      ["up", "init", null, null],
      ["up", "Up", null, null],
      ["twice", "init", null, null],
      ["twice", "Up", "C", 1],
      ["twice", "Up", "C", 2],
    ]);
    expect(log.events[4].state).toEqual({ n: 2, s: [1, 2] });
  });

  it("registers one test per generated test", async () => {
    const registered: [string, () => Promise<void>][] = [];
    forEachTest(file, () => new Counter(), (name, body) => registered.push([name, body]));
    expect(registered.map(([n]) => n)).toEqual(["up", "twice"]);
    await registered[0][1]();
    const failing: [string, () => Promise<void>][] = [];
    forEachTest(file, () => new Counter(3), (name, body) => failing.push([name, body]), {});
    await expect(failing[0][1]()).rejects.toThrow("step 1 (Up): expected n = 1, the code has 3");
  });
});

describe("same", () => {
  it("compares sets without regard to order", () => {
    const set = { set: "int" };
    expect(same(set, [1, 2], [2, 1])).toBe(true);
    expect(same(set, [1, 2], [2, 3])).toBe(false);
    expect(same(set, [1, 2], [1])).toBe(false);
    expect(same(set, [1], [1, 2])).toBe(false);
    expect(same(set, [1], [1, 1])).toBe(false);
    expect(same(set, [1, 2], [1, 1])).toBe(false);
    expect(same(set, [1, 1], [1, 2])).toBe(false);
    expect(same(set, [1], { a: 1 })).toBe(false);
    expect(same(set, { a: 1 }, [1])).toBe(false);
    expect(same({ set: { set: "int" } }, [[1, 2], [3]], [[3], [2, 1]])).toBe(true);
  });

  it("follows lists, tuples, maps, records, variants and optionals", () => {
    expect(same(undefined, 1, 1)).toBe(true);
    expect(same(undefined, [1, 2], [2, 1])).toBe(false);
    expect(same(undefined, [1], [1, 2])).toBe(false);
    expect(same({ list: { set: "int" } }, [[1, 2]], [[2, 1]])).toBe(true);
    const tuple = { tuple: ["int", { set: "int" }] };
    expect(same(tuple, [1, [1, 2]], [1, [2, 1]])).toBe(true);
    expect(same(tuple, [1, [1, 2]], [2, [2, 1]])).toBe(false);
    const map = { map: ["int", { set: "int" }] };
    expect(same(map, { "1": [1, 2] }, { "1": [2, 1] })).toBe(true);
    expect(same(map, { "1": [1, 2] }, { "2": [2, 1] })).toBe(false);
    expect(same(map, { "1": [1] }, { "1": [1], "2": [] })).toBe(false);
    expect(same(map, { "1": [1] }, [[1, [1]]])).toBe(false);
    const opt = { optional: { set: "int" } };
    expect(same(opt, null, null)).toBe(true);
    expect(same(opt, [1, 2], [2, 1])).toBe(true);
    expect(same(opt, null, [])).toBe(false);
    expect(same(opt, [], null)).toBe(false);
    const rec = { record: { s: { set: "int" }, n: "int" } };
    expect(same(rec, { s: [1, 2], n: 1 }, { n: 1, s: [2, 1] })).toBe(true);
    expect(same(rec, { s: [1, 2], n: 1 }, { n: 1 })).toBe(false);
    expect(same(rec, { s: [1, 2], n: 1 }, { n: 1, t: [1, 2] })).toBe(false);
    expect(same("int", { a: 1 }, { a: 1 })).toBe(true);
    const variant = { variant: { Put: { s: { set: "int" } }, Empty: {} } };
    expect(same(variant, { Put: { s: [1, 2] } }, { Put: { s: [2, 1] } })).toBe(true);
    expect(same(variant, { Put: { s: [1, 2] } }, { Put: { s: [3] } })).toBe(false);
    expect(same(variant, { Put: { s: [] } }, { Get: { s: [] } })).toBe(false);
    expect(same(variant, { Put: { s: [] } }, { Put: { s: [] }, Get: {} })).toBe(false);
    expect(same(variant, { Put: { s: [] }, Get: {} }, { Put: { s: [] } })).toBe(false);
    expect(same(variant, { Odd: {} }, { Odd: {} })).toBe(true);
    expect(same(variant, "Empty", "Empty")).toBe(true);
    expect(same(variant, "Empty", { Put: { s: [] } })).toBe(false);
  });
});

describe("who", () => {
  it("names the acting copy", () => {
    expect(who({ state: {} })).toBeUndefined();
    expect(who({ actor: "A", state: {} })).toBe("A");
    expect(who({ actor: "A", id: 2, state: {} })).toBe("A[2]");
    expect(who({ actor: "A", id: "x", state: {} })).toBe("A[x]");
  });
});

describe("the receipt for qedo", () => {
  let dir: string;
  let path: string;
  const old = process.env.QEDO_RECEIPT;
  beforeAll(() => {
    dir = mkdtempSync(join(tmpdir(), "qedo-receipt-"));
    path = join(dir, "receipt");
  });
  afterAll(() => {
    if (old === undefined) delete process.env.QEDO_RECEIPT;
    else process.env.QEDO_RECEIPT = old;
    rmSync(dir, { recursive: true });
  });
  const counter = (id?: string) => parseTests(JSON.stringify({ qedo_tests: 1, id, tests: file.tests.map((t) => ({ ...t, steps: t.steps.slice(0, 1) })) }));

  it("notes each passed test", async () => {
    process.env.QEDO_RECEIPT = path;
    const tests = counter("ab12");
    expect(tests.id).toBe("ab12");
    // Qedo makes the file, so nobody else does.
    expect((await runTests(tests, () => new Counter())).passed).toBe(true);
    expect(existsSync(path)).toBe(false);
    writeFileSync(path, "");
    await runTests(tests, () => new Counter());
    expect(readFileSync(path, "utf8")).toBe("ab12\tup\nab12\ttwice\n");
    writeFileSync(path, "");
    await runTests(file, () => new Counter(2));
    expect(readFileSync(path, "utf8")).toBe("");
    await runTests(counter(), () => new Counter());
    expect(readFileSync(path, "utf8")).toBe("\tup\n\ttwice\n");
  });

  it("does nothing without the variable or outside Node", async () => {
    writeFileSync(path, "");
    delete process.env.QEDO_RECEIPT;
    expect((await runTests(counter("ab12"), () => new Counter())).passed).toBe(true);
    vi.stubGlobal("process", undefined);
    const result = await runTests(counter("ab12"), () => new Counter());
    vi.unstubAllGlobals();
    expect(result.passed).toBe(true);
    expect(readFileSync(path, "utf8")).toBe("");
  });
});
