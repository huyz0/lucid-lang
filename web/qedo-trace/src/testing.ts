import { toJson, type Json } from "./json.js";
import type { Tracer } from "./tracer.js";

/** One step of a test, in the same form as a logged step event. */
export interface Step {
  init?: boolean;
  step?: string;
  actor?: string;
  id?: Json;
  /** The arguments of an action with parameters, by name. */
  args?: { [name: string]: Json };
  /** The whole state after the step, by variable name. */
  state: { [name: string]: Json };
  /** The model allows other outcomes; the adapter should make the code take this one. */
  open?: boolean;
  /** Attempt a disabled action and require refusal without mutation. */
  refuse?: boolean;
}

export interface TestCase {
  name: string;
  /** The initial state first, then the steps to take. */
  steps: Step[];
}

/** A file written by `qedo tests`. */
export interface TestFile {
  model: string;
  /** Tells the tests of this file from others. */
  id?: string;
  /** Each variable's type, as `qedo tests` describes it. */
  types: { [name: string]: Json };
  tests: TestCase[];
}

/** Connects tests to the code under test. Any method may be async. */
export interface Adapter {
  /** Puts the code in the test's initial state (`init.state`). */
  reset(init: Step): void | Promise<void>;
  /** Makes the code take a step. Throw if the code refuses it. */
  run(step: Step): void | Promise<void>;
  /** The variables the code can report, by model name. Variables left out are not compared. */
  observe(): { [name: string]: unknown } | Promise<{ [name: string]: unknown }>;
}

export interface TestResult {
  name: string;
  /** The first difference, if any. */
  failure?: string;
}

export interface Report {
  results: TestResult[];
  passed: boolean;
  /** "3 of 4 tests passed" and each failure on its own line. */
  summary: string;
}

const isObject = (v: unknown): v is { [key: string]: Json } =>
  typeof v === "object" && v !== null && !Array.isArray(v);

/** A number that reading the JSON may have rounded. */
function tooLarge(v: Json | undefined): number | undefined {
  if (typeof v === "number") return Math.abs(v) > Number.MAX_SAFE_INTEGER ? v : undefined;
  if (typeof v !== "object" || v === null) return undefined;
  return Object.values(v)
    .map(tooLarge)
    .find((n) => n !== undefined);
}

/** Reads a file written by `qedo tests`. Throws if it is not one. */
export function parseTests(text: string): TestFile {
  let doc: unknown;
  try {
    doc = JSON.parse(text);
  } catch (e) {
    throw new Error(`not a test file: ${(e as Error).message}`);
  }
  if (!isObject(doc) || doc.qedo_tests !== 1) throw new Error("not a test file: `qedo_tests` must be 1");
  if (!Array.isArray(doc.tests)) throw new Error("not a test file: no `tests`");
  const tests = doc.tests.map((t): TestCase => {
    if (!isObject(t) || !Array.isArray(t.steps)) throw new Error("a test needs `steps`");
    const steps = t.steps.map((s): Step => {
      if (!isObject(s)) throw new Error("a step must be an object");
      const large = [s.id, s.args, s.state].map(tooLarge).find((n) => n !== undefined);
      if (large !== undefined) {
        throw new Error(
          `a test has a number of about ${large}, but JavaScript holds whole numbers only up to 2^53 - 1. ` +
            "Use smaller numbers in the model",
        );
      }
      return {
        init: s.init === true,
        step: typeof s.step === "string" ? s.step : undefined,
        actor: typeof s.actor === "string" ? s.actor : undefined,
        id: s.id,
        ...(isObject(s.args) ? { args: s.args } : {}),
        state: isObject(s.state) ? s.state : {},
        open: s.open === true,
        ...(s.refuse === true ? { refuse: true } : {}),
      };
    });
    if (steps[0]?.init !== true) throw new Error("a test must start with its initial state");
    return { name: typeof t.name === "string" ? t.name : "test", steps };
  });
  return {
    model: typeof doc.model === "string" ? doc.model : "",
    ...(typeof doc.id === "string" ? { id: doc.id } : {}),
    types: isObject(doc.types) ? doc.types : {},
    tests,
  };
}

/** The acting copy as the model writes it: `Teller[1]`, `Server`, or undefined. */
export function who(step: Step): string | undefined {
  if (step.actor === undefined) return undefined;
  if (step.id === undefined) return step.actor;
  return `${step.actor}[${typeof step.id === "string" ? step.id : JSON.stringify(step.id)}]`;
}

/**
 * The argument for a parameter. Throws if there is none, as in a test file
 * written before the model had the parameter.
 */
export function arg(step: Step, name: string): Json {
  if (step.args === undefined || !Object.hasOwn(step.args, name)) {
    throw new Error(`the test has no argument \`${name}\`; write the tests again with \`qedo tests\``);
  }
  return step.args[name];
}

function describe(step: Step): string {
  const w = who(step);
  let name = step.step ?? "";
  if (step.args !== undefined) {
    const args = Object.entries(step.args).map(([k, v]) => `${k}: ${typeof v === "string" ? v : JSON.stringify(v)}`);
    name += `(${args.join(", ")})`;
  }
  return w === undefined ? name : `${w} ${name}`;
}

/** Equal as values of a type: sets in any order but with each value once, numbers by value. */
export function same(type: Json | undefined, a: Json, b: Json): boolean {
  const inner = (key: string): Json | undefined => (isObject(type) ? type[key] : undefined);
  const set = inner("set");
  if (set !== undefined) {
    if (!Array.isArray(a) || !Array.isArray(b)) return false;
    const has = (zs: Json[], x: Json) => zs.some((z) => same(set, x, z));
    // The model has each value once, so code that has one twice is wrong.
    return a.length === b.length && a.every((x) => has(b, x)) && b.every((y) => has(a, y));
  }
  const map = inner("map");
  if (Array.isArray(map) && isObject(a) && isObject(b)) {
    const ka = Object.keys(a);
    return ka.length === Object.keys(b).length && ka.every((k) => k in b && same(map[1], a[k], b[k]));
  }
  const variant = inner("variant");
  if (isObject(variant) && isObject(a) && isObject(b)) {
    const [name] = Object.keys(a);
    if (Object.keys(a).length !== 1 || Object.keys(b).length !== 1 || !(name in b)) return false;
    return same({ record: variant[name] ?? null }, a[name], b[name]);
  }
  const optional = inner("optional");
  if (optional !== undefined) {
    // null only equals null in what follows.
    if (a === null && b === null) return true;
    return same(optional, a, b);
  }
  if (Array.isArray(a) && Array.isArray(b)) {
    const list = inner("list");
    const tuple = inner("tuple");
    const elem = (i: number) => (list !== undefined ? list : Array.isArray(tuple) ? tuple[i] : undefined);
    return a.length === b.length && a.every((x, i) => same(elem(i), x, b[i]));
  }
  if (isObject(a) && isObject(b)) {
    const record = inner("record");
    const field = (k: string) => (isObject(record) ? record[k] : undefined);
    const ka = Object.keys(a);
    return ka.length === Object.keys(b).length && ka.every((k) => k in b && same(field(k), a[k], b[k]));
  }
  return a === b;
}

/** Compares what the code reports with the expected state; returns the difference. */
function compare(types: TestFile["types"], step: Step, seen: { [name: string]: unknown }): string | undefined {
  for (const [k, raw] of Object.entries(seen)) {
    if (!(k in step.state)) return `the code reports \`${k}\`, which the model does not have`;
    const v = toJson(raw);
    if (!same(types[k], step.state[k], v)) {
      return `expected ${k} = ${JSON.stringify(step.state[k])}, the code has ${JSON.stringify(v)}`;
    }
  }
  return undefined;
}

export interface RunOptions {
  /**
   * Also write each observed state as a step event, one run per test, so
   * `qedo verify` can check runs whose steps were `open`.
   */
  record?: (testName: string) => Tracer;
}

function emit(tracer: Tracer | undefined, step: Step, seen: { [name: string]: unknown }): void {
  if (tracer === undefined || step.refuse) return;
  const e = step.init === true ? tracer.init() : tracer.step(step.step ?? "");
  if (step.actor !== undefined) e.actor(step.actor, step.id ?? undefined);
  for (const [k, v] of Object.entries(seen)) e.set(k, v);
  e.emit();
}

/**
 * Tells `qedo tests … -- COMMAND` that a test passed, through the file that it
 * names. Without the note, Qedo reports the test as not run, so errors need no
 * word. There is no import of `node:fs`: this file also loads in a browser.
 */
function notePassed(file: TestFile, test: string): void {
  try {
    const path = process.env.QEDO_RECEIPT;
    if (!path) return;
    const { appendFileSync, constants } = process.getBuiltinModule("node:fs");
    // Unlike "a", this does not make the file.
    const flag = constants.O_APPEND | constants.O_WRONLY;
    appendFileSync(path, `${file.id ?? ""}\t${test}\n`, { flag } as object);
  } catch {
    // Not in Node, or the file is gone.
  }
}

/** Runs one test; returns its first difference, if any. */
export async function runTest(
  file: TestFile,
  test: TestCase,
  adapter: Adapter,
  options: RunOptions = {},
): Promise<string | undefined> {
  const failure = await firstDifference(file, test, adapter, options);
  if (failure === undefined) notePassed(file, test.name);
  return failure;
}

async function firstDifference(
  file: TestFile,
  test: TestCase,
  adapter: Adapter,
  options: RunOptions,
): Promise<string | undefined> {
  const tracer = options.record?.(test.name);
  const [init, ...rest] = test.steps;
  await adapter.reset(init);
  let seen = await adapter.observe();
  emit(tracer, init, seen);
  const first = compare(file.types, init, seen);
  if (first !== undefined) return `initial state: ${first}`;
  for (const [i, step] of rest.entries()) {
    const what = `step ${i + 1} (${describe(step)})`;
    try {
      await adapter.run(step);
    } catch (e) {
      const reason = step.refuse ? "refusal check failed" : "the code refused it";
      return `${what}: ${reason}: ${e instanceof Error ? e.message : String(e)}`;
    }
    seen = await adapter.observe();
    emit(tracer, step, seen);
    const diff = compare(file.types, step, seen);
    if (diff !== undefined) {
      const open = step.open === true ? " (the model allows other outcomes here; make the code take this one)" : "";
      return `${what}: ${diff}${open}`;
    }
  }
  return undefined;
}

/** Runs every test with a fresh adapter. */
export async function runTests(file: TestFile, newAdapter: () => Adapter, options: RunOptions = {}): Promise<Report> {
  const results: TestResult[] = [];
  for (const t of file.tests) {
    const failure = await runTest(file, t, newAdapter(), options);
    results.push(failure === undefined ? { name: t.name } : { name: t.name, failure });
  }
  const failed = results.filter((r) => r.failure !== undefined);
  const summary =
    `${results.length - failed.length} of ${results.length} tests passed\n` +
    failed.map((r) => `  ✗ ${r.name}: ${r.failure}\n`).join("");
  return { results, passed: failed.length === 0, summary };
}

/**
 * Registers one test-framework test per generated test, e.g.
 * `forEachTest(file, () => new MyAdapter(), it)` with vitest, jest or
 * `node:test`. A test fails with its first difference.
 */
export function forEachTest(
  file: TestFile,
  newAdapter: () => Adapter,
  register: (name: string, body: () => Promise<void>) => unknown,
  options: RunOptions = {},
): void {
  for (const t of file.tests) {
    register(t.name, async () => {
      const failure = await runTest(file, t, newAdapter(), options);
      if (failure !== undefined) throw new Error(failure);
    });
  }
}
