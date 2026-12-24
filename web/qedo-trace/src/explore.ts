/**
 * Looking for a race: {@link explore} runs calls that happen at the same time
 * in every order and checks each run against a model. It needs Node, so it is
 * not part of the main module: import it from `@qedo/trace/explore`.
 */
import { AsyncLocalStorage } from "node:async_hooks";
import { execFile } from "node:child_process";
import { mkdtemp, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import * as timers from "node:timers";
import { toJson, type Json } from "./json.js";
import { Tracer, type StepEvent } from "./tracer.js";

/**
 * How many steps of the model a call took: `true` or nothing is one, `false`
 * is none, and a number is itself.
 */
export type Steps = boolean | number | void;

/** The calls that happen at the same time on one new copy of the code. */
export interface System {
  /**
   * The calls by name, such as `"Teller 1"`. Each returns whether it took its
   * step, or how many it took. It must have logged that many.
   */
  calls: { [name: string]: () => Steps | Promise<Steps> };
  /**
   * Returns every variable of the model by name. It is read before the first
   * call and after the last one. A variable that it leaves out is checked only
   * where a step logs it.
   */
  state: () => object | Promise<object>;
}

/** Changes how {@link explore} works. The default tries every order. */
export interface ExploreOptions {
  /** How many orders to try at most: 1000. `explore` fails if there are more, unless `sample` is set. */
  max?: number;
  /** Tries this many random orders instead of all. */
  sample?: number;
  /** Changes which orders `sample` draws. */
  seed?: number;
  /** Tries a single order, as a failure names it: `"1,2,2,1"`. */
  only?: string;
  /**
   * How long a call may take between two checkpoints, and how long it may take
   * to make the system or to read its state, in milliseconds: 2000. Keep it
   * below the limit of the test runner, which could not tell the reason.
   */
  timeout?: number;
  /** Names the model, if the file has several. */
  model?: string;
}

/** How many checkpoints a call may reach. One that waits for another in a loop would reach them for ever. */
const MAX_CHECKPOINTS = 100;

const NO_VALUES = "Without the values, a lost update would look right";
const MUST_REPEAT =
  "The code must do the same each time, so it cannot depend on clocks, random numbers or anything that outlives one order";

// Taken now, since a test may replace them with fake ones.
const { setImmediate, setTimeout, clearTimeout } = timers;

/**
 * Looks for a race. It runs the calls of a system in every order that their
 * checkpoints allow, each time on a new system, and checks with `qedo verify`
 * that every run follows the model. It rejects with one of the orders that do
 * not, so the test must `await` it.
 *
 * The code logs its steps with the tracer it is given, and awaits
 * {@link Tracer.checkpoint} where another call may come in between, such as
 * next to another `await`. Only one call runs at a time, up to its next
 * checkpoint. The code must do the same each time: it cannot depend on clocks,
 * random numbers or anything that outlives one order, such as a variable of a
 * module. A call must not wait for something that only another call does, and
 * it must await everything that it starts.
 *
 * It needs the `qedo` command: the one that the environment variable `QEDO`
 * names, or `qedo` on the `PATH`.
 */
export async function explore(
  model: string,
  newSystem: (tracer: Tracer) => System | Promise<System>,
  options: ExploreOptions = {},
): Promise<void> {
  const qedo = process.env.QEDO || "qedo";
  let summary;
  try {
    summary = await check(newSystem, options, (log) => verify(qedo, model, options.model, log));
  } catch (why) {
    if (!(why instanceof Problem)) throw why;
    throw new Error("explore: " + why.message, { cause: why.cause });
  }
  // The name, since tests that run at the same time print into each other.
  console.log(`explore ${model}: ${summary}`);
}

/** Why the orders could not be checked, or which do not follow the model. */
class Problem extends Error {}

/** What a check of a log found: the text of the result, and the names of the runs that fail. */
interface Verdict {
  text: string;
  failed: string[];
}

type Verifier = (log: string) => Promise<Verdict>;
type NewSystem = (tracer: Tracer) => System | Promise<System>;

/** What happened in one order. */
interface OrderRun {
  /** The calls that were let on, one after the other, from 1: `1,2,2,1`. */
  name: string;
  order: number[];
  names: string[];
  /** The calls that could have been let on at each place. */
  live: number[][];
  /** How many steps each call took. */
  steps: number[];
  events: StepEvent[];
  conductor: Conductor;
}

/** The events as a log. They are in order, since one call ran at a time. */
function toLog(run: OrderRun): string {
  return run.events.map((event, seq) => JSON.stringify({ qedo: { ...event, run: run.name, seq } }) + "\n").join("");
}

const token = (order: number[]) => order.map((call) => call + 1).join(",");

/** @internal */
export async function check(newSystem: NewSystem, options: ExploreOptions, verifier: Verifier): Promise<string> {
  const { max = 1000, sample, only, timeout = 2000 } = options;
  if (![max, sample ?? 1].every((n) => Number.isInteger(n) && n > 0)) {
    throw new Problem("`max` and `sample` must be whole numbers from 1");
  }
  if (!(timeout > 0)) throw new Problem("`timeout` must be longer than 0");
  if (only !== undefined && sample !== undefined) throw new Problem("set only one of `only` and `sample`");

  const runs: OrderRun[] = [];
  const run = (choose: Chooser) => runOrder(newSystem, timeout, choose);
  let whole = true;
  let stopped: Problem | undefined;
  try {
    if (only !== undefined) await runOnly(run, runs, only);
    else if (sample !== undefined) await runSample(run, runs, sample, options.seed ?? 0);
    else whole = await runAll(run, runs, max);
  } catch (why) {
    // Orders that ran before are still checked: a race in them comes first.
    if (runs.length === 0) throw why;
    stopped = why as Problem;
  }

  const { failed } = await verifier(runs.map(toLog).join(""));
  if (failed.length > 0) {
    const why = await describeFailure(runs, failed, verifier);
    if (!stopped) throw new Problem(why);
    throw new Problem(`${why}\nNo other orders were tried: ${stopped.message}`, { cause: stopped.cause });
  }
  // Whatever could make a pass worthless is a failure.
  if (stopped) throw stopped;
  for (const { name, conductor } of runs) {
    if (conductor.wrong) throw new Problem(`after the order ${name}, ${conductor.wrong}`);
  }
  if (!whole) {
    throw new Problem(
      `there are more than ${max} orders; the first ${max} follow the model. Raise \`max\`, make fewer calls, or set \`sample\``,
    );
  }
  const names = runs[0].names;
  const accepted = names.map((_, call) => runs.filter((r) => r.steps[call] > 0).length);
  if (accepted.every((n) => n === 0)) {
    throw new Problem("the code refused every call in every order, so nothing was checked");
  }
  if (runs.every((r) => r.order.length === names.length)) {
    throw new Problem(
      "no call reached a checkpoint, so each ran as a whole and no race could show. Await `checkpoint` where another call may come in between",
    );
  }
  let summary = `orders of ${names.length} calls that follow the model: ${runs.length}`;
  if (sample !== undefined) summary += `, from ${sample} random draws, not all that are possible`;
  if (only !== undefined) summary += ", because `only` is set. The others were not tried";
  names.forEach((name, call) => {
    if (accepted[call] === 0) summary += `; the code refused ${who(name, call)} in every order`;
  });
  const total = runs.length * names.length;
  const refused = accepted.reduce((left, n) => left - n, total);
  if (refused > 0) {
    summary += `; the code refused ${refused} of ${total} calls, and whether the model allows them was not checked`;
  }
  return summary;
}

/** Tells about the order with the fewest switches between calls among those that fail: it is the easiest to follow. */
async function describeFailure(runs: OrderRun[], failed: string[], verifier: Verifier): Promise<string> {
  const SHOWN = 10;
  const switches = (run: OrderRun) => run.order.filter((call, at) => call !== run.order[at - 1]).length;
  const names = new Set(failed);
  const [best] = runs.filter((run) => names.has(run.name)).sort((a, b) => switches(a) - switches(b));
  if (!best) throw new Problem("`qedo verify` named a run that is not in the log");
  let text = `${failed.length} of ${runs.length} orders fail.\nIn the order ${best.name}, where each number is a call that runs up to its next checkpoint or its end:\n`;
  best.names.forEach((name, call) => (text += `  ${call + 1} is ${name}\n`));
  text += (await verifier(toLog(best))).text;
  text += `To run only this order, set \`only: "${best.name}"\`.`;
  const others = failed.filter((name) => name !== best.name);
  if (others.length > 0) text += "\nOther orders that fail: " + others.slice(0, SHOWN).join("  ");
  if (others.length > SHOWN) text += `  and ${others.length - SHOWN} more`;
  return text;
}

/** Picks the call to let on at a place, among those that are live, from the lowest number. */
type Chooser = (at: number, live: number[]) => number;
type Run = (choose: Chooser) => Promise<OrderRun>;

async function runOnly(run: Run, runs: OrderRun[], only: string): Promise<void> {
  const order = only.split(",").map((call) => (/^\s*[1-9]\d*\s*$/.test(call) ? Number(call) - 1 : -1));
  if (order.includes(-1)) throw new Problem(`${JSON.stringify(only)} is not an order of calls, such as "1,2,2,1"`);
  const done = await run((at, live) => {
    if (!live.includes(order[at])) throw new Problem(`the calls cannot run in the order ${only}`);
    return order[at];
  });
  if (done.order.length !== order.length) throw new Problem(`the calls ended before the order ${only} did`);
  runs.push(done);
}

async function runSample(run: Run, runs: OrderRun[], sample: number, seed: number): Promise<void> {
  const random = randomFrom(seed);
  const seen = new Map<string, string>();
  for (let i = 0; i < sample; i++) {
    const done = await run((_, live) => live[Math.floor(random() * live.length)]);
    const events = sorted(done.events as Json);
    const before = seen.get(done.name);
    if (before === undefined) {
      seen.set(done.name, events);
      runs.push(done);
    } else if (before !== events) {
      throw new Problem(`the order ${done.name} gave other events the second time. ${MUST_REPEAT}`);
    }
  }
}

/**
 * Every order: takes the first call that is live, and in the next run another
 * call at the last place that has one left to try. Returns whether all fit.
 */
async function runAll(run: Run, runs: OrderRun[], max: number): Promise<boolean> {
  let prefix: number[] = [];
  let known: number[][] = [];
  while (runs.length < max) {
    const done = await run((at, now) => {
      if (at < known.length && token(known[at]) !== token(now)) {
        throw new Problem(`the same order of calls did not end or stop at the same places twice. ${MUST_REPEAT}`);
      }
      return prefix[at] ?? now[0];
    });
    runs.push(done);
    const { order, live } = done;
    let at = order.length - 1;
    while (at >= 0 && order[at] === live[at][live[at].length - 1]) at--;
    if (at < 0) return true;
    prefix = [...order.slice(0, at), live[at].find((call) => call > order[at])!];
    known = live.slice(0, at + 1);
  }
  return false;
}

/** JSON with lists and names in one order: a set may have been written in the order it was filled. */
function sorted(value: Json): string {
  if (Array.isArray(value)) return `[${value.map(sorted).sort().join()}]`;
  if (value === null || typeof value !== "object") return JSON.stringify(value);
  const fields = Object.entries(value).map(([name, field]) => JSON.stringify(name) + ":" + sorted(field));
  return `{${fields.sort().join()}}`;
}

/** Mulberry32: good enough to draw orders. `Math.random` takes no seed. */
function randomFrom(seed: number): () => number {
  let state = seed;
  return () => {
    state = (state + 0x6d2b79f5) | 0;
    let z = Math.imul(state ^ (state >>> 15), state | 1);
    z ^= z + Math.imul(z ^ (z >>> 7), z | 61);
    return ((z ^ (z >>> 14)) >>> 0) / 2 ** 32;
  };
}

const who = (name: string, call: number) => `call ${call + 1} (${name})`;
const plural = (n: number) => `${n} step${n === 1 ? "" : "s"}`;

/** Rejects for this reason if something takes too long. */
async function limit<T>(timeout: number, late: string, something: Promise<T>): Promise<T> {
  let timer: NodeJS.Timeout | undefined;
  const alarm = new Promise<never>((_, reject) => {
    // A longer timer would fire at once.
    timer = setTimeout(() => reject(new Problem(late)), Math.min(timeout, 2 ** 31 - 1));
  });
  try {
    return await Promise.race([something, alarm]);
  } finally {
    clearTimeout(timer);
  }
}

/** Runs code of the user that is no call; `what` tells which. */
function guard<T>(timeout: number, what: string, run: () => T | Promise<T>): Promise<T> {
  const done = (async () => run())().catch((why) => {
    throw new Problem(`${what} threw ${describe(why)}`, { cause: why });
  });
  return limit(timeout, `${what} did not end within ${timeout} ms. If it is only slow, raise \`timeout\``, done);
}

function describe(why: unknown): string {
  try {
    return String(why);
  } catch {
    return "something that is no text";
  }
}

/** Why a call stopped: at a checkpoint, at its end, or for a problem. */
type Stop = "checkpoint" | { steps: unknown } | { problem: string; cause?: unknown };

/** What is no call: it makes the system or reads the state. */
type Around = "system" | "first state" | "last state";

/** The part of an order that some code belongs to. */
type Part = { conductor: Conductor; call: number | Around };

/** Follows every `await`, timer and callback that a part starts. */
const part = new AsyncLocalStorage<Part>();

/** Lets one call run at a time. */
class Conductor {
  readonly events: StepEvent[] = [];
  /** What code did first that should not have run. */
  wrong: string | undefined;
  /** The part whose turn it is. */
  private turn: Part["call"] | "none" = "none";
  /** What lets on the calls that are at a checkpoint. */
  private readonly gates = new Map<number, () => void>();
  private stop: (why: Stop) => void = () => {};

  /**
   * Stops the call that is running. The number that the code gives is not
   * needed: no other call can be here.
   *
   * When an order is given up, the calls that are stopped stay so for ever.
   * Ending them with an error would run code of theirs that expects to go on.
   */
  readonly checkpoint = (): Promise<void> => {
    const me = this.part();
    if (typeof me !== "number") {
      // Not by `me` alone: what reads the first state may start a connection
      // that calls use later. A loop that waits here must not keep Node busy.
      if (this.turn === "system" || this.turn === me) return settle();
      this.disturb(
        "code that no call started reached a checkpoint, such as a callback of a connection, or a loop that began when the system was made. Only the calls themselves may",
      );
      return new Promise(() => {});
    }
    if (!this.mayRun(me)) return new Promise(() => {});
    return new Promise((resolve) => {
      this.gates.set(me, resolve);
      this.stop("checkpoint");
    });
  };

  readonly log = (event: StepEvent): void => {
    const me = this.part();
    if (typeof me === "number") this.mayRun(me);
    else if (this.turn === "none") {
      this.disturb("code that no call started logged a step while no call was running. A call must wait for its steps");
    }
    this.events.push(event);
  };

  /** Lets a call run up to its next checkpoint or its end. */
  let(call: number, run: () => unknown): Promise<Stop> {
    this.turn = call;
    return new Promise((resolve) => {
      this.stop = resolve;
      const resume = this.gates.get(call);
      if (resume) {
        this.gates.delete(call);
        return resume();
      }
      const end = (stop: Stop) => {
        if (!this.mayRun(call)) return;
        this.turn = "none";
        this.stop(stop);
      };
      this.as(call, async () => run()).then(
        (steps) => end({ steps }),
        (why) => end({ problem: `threw ${describe(why)}`, cause: why }),
      );
    });
  }

  /**
   * Runs code that is no call; `what` names it. Ends at once when other code
   * goes on, since this one may wait for it.
   */
  async around<T>(part: Around, what: string, timeout: number, run: () => T | Promise<T>): Promise<T> {
    this.turn = part;
    const disturbed = new Promise<never>((_, reject) => (this.stop = reject));
    try {
      return await guard(timeout, what, () => Promise.race([disturbed, this.as(part, async () => run())]));
    } catch (why) {
      throw this.wrong ? new Problem(this.wrong) : why;
    } finally {
      this.turn = "none";
    }
  }

  private as<T>(call: Part["call"], run: () => T): T {
    return part.run({ conductor: this, call }, run);
  }

  private part(): Part["call"] | undefined {
    const me = part.getStore();
    if (me?.conductor === this) return me.call;
    if (this.turn === "none") {
      // This order is over, and another one runs.
      me?.conductor.disturb(
        "the code used the tracer of an earlier order. Make a new system with the new tracer each time",
      );
    }
    return undefined;
  }

  /** Whether it is the turn of a call, and it is not at a checkpoint. */
  private mayRun(call: number): boolean {
    const may = call === this.turn && !this.gates.has(call);
    if (!may) {
      this.disturb(
        `call ${call + 1} went on while it was not its turn. Write \`await\` before every \`checkpoint\` and before everything that a call starts.` +
          " Parts of a call that run at the same time, such as in a `Promise.all`, must not reach a checkpoint." +
          " A connection or worker that a call opens stays a part of it, also when other calls use it: open it when the system is made",
      );
    }
    return may;
  }

  private disturb(why: string): void {
    this.wrong ??= why;
    this.stop({ problem: why });
  }
}

/** Lets the code go on that waits for nothing, such as a call that something did not await. */
const settle = () => new Promise<void>((resolve) => setImmediate(resolve));

/** Makes a new system and runs its calls, one at a time. */
async function runOrder(newSystem: NewSystem, timeout: number, choose: Chooser): Promise<OrderRun> {
  const conductor = new Conductor();
  const { events } = conductor;
  const tracer = new Tracer(conductor.log, { checkpoint: conductor.checkpoint });
  const system = await conductor.around("system", "making the system", timeout, () => newSystem(tracer));
  if (!system?.calls || !system.state) throw new Problem("the system needs `calls` and `state`");
  const readState = async (part: Around) => {
    const read = async () => toJson(await system.state());
    const state = await conductor.around(part, "reading the state", timeout, read);
    await settle();
    if (conductor.wrong) throw new Problem(conductor.wrong);
    if (state === null || typeof state !== "object" || Array.isArray(state)) {
      throw new Problem(`the state must be an object with the variables by name, not ${JSON.stringify(state)}`);
    }
    if (Object.keys(state).length === 0) throw new Problem(`the state has no variables. ${NO_VALUES}`);
    return state;
  };
  const names = Object.keys(system.calls);
  const calls = Object.values(system.calls);
  if (calls.length < 2) throw new Problem("there must be two calls or more: a call on its own has no race");
  const init = await readState("first state");
  if (events.length > 0) {
    throw new Problem(
      "the code logged an event before its first call; `explore` logs the initial and the final state itself",
    );
  }

  const order: number[] = [];
  const live: number[][] = [];
  const steps = calls.map(() => 0);
  const logged = calls.map(() => 0);
  const checkpoints = calls.map(() => 0);
  let left = calls.map((_, call) => call);
  let total = 0;
  while (left.length > 0) {
    const call = choose(order.length, left);
    order.push(call);
    live.push(left);
    const name = who(names[call], call);
    const wrong = `in the order ${token(order)}, ${name} `;
    const late = `${wrong}did not go on within ${timeout} ms. It may wait for a lock that another call holds at a checkpoint (move that checkpoint out of the lock), for a fake timer, or for something else that another call does, which cannot be explored. If it is only slow, raise \`timeout\``;
    const stop = await limit(timeout, late, conductor.let(call, calls[call]));
    await settle();
    if (conductor.wrong) throw new Problem(`in the order ${token(order)}, ${conductor.wrong}`);
    logged[call] += events.length - total;
    total = events.length;
    if (stop === "checkpoint") {
      if (++checkpoints[call] > MAX_CHECKPOINTS) {
        throw new Problem(
          `${name} reached more than ${MAX_CHECKPOINTS} checkpoints. If it waits for another call in a loop, it cannot be explored`,
        );
      }
      continue;
    }
    if ("problem" in stop) throw new Problem(wrong + stop.problem, { cause: stop.cause });
    steps[call] = toSteps(stop.steps, wrong);
    if (logged[call] !== steps[call]) {
      throw new Problem(
        `${wrong}returned that it took ${plural(steps[call])}, but it logged ${logged[call]}. \`true\` and nothing mean one step, \`false\` means none. For several, return a number`,
      );
    }
    left = left.filter((other) => other !== call);
  }
  const name = token(order);
  let end;
  try {
    end = await readState("last state");
  } catch (why) {
    const { message, cause } = why as Problem;
    throw new Problem(`in the order ${name}, ${message}`, { cause });
  }
  if (events.length !== total) {
    throw new Problem(
      `in the order ${name}, an event was logged after the calls had returned. A call must log its steps before it returns, and the state must log none`,
    );
  }
  const all = [{ init: true, state: init }, ...events, { end: true, state: end }];
  return { name, order, names, live, steps, events: all, conductor };
}

/** How many steps a call says that it took. */
function toSteps(value: unknown, wrong: string): number {
  if (value === undefined) return 1;
  const steps = Number(value);
  if ((typeof value !== "boolean" && typeof value !== "number") || !Number.isInteger(steps) || steps < 0) {
    throw new Problem(`${wrong}must return whether it took its step, or how many it took, not ${describe(value)}`);
  }
  return steps;
}

/**
 * Checks a log with the `qedo` command. Runs that could not be checked (?) are
 * named only if no run is wrong (✗).
 *
 * @internal
 */
export async function verify(qedo: string, file: string, model: string | undefined, log: string): Promise<Verdict> {
  const dir = await mkdtemp(join(tmpdir(), "qedo-explore-"));
  try {
    const path = join(dir, "explore.log");
    await writeFile(path, log);
    const args = ["verify", "--complete", file, path];
    if (model !== undefined) args.push("--model", model);
    const { code, out, err } = await execute(qedo, args);
    // The file is gone when the text is read.
    const text = out.replaceAll(path, "the log");
    const named = (mark: string) =>
      [...text.matchAll(/^ {2}([✗?]) run "([0-9,]+)" /gm)].filter((line) => line[1] === mark).map((line) => line[2]);
    let failed = named("✗");
    if (failed.length === 0) failed = named("?");
    if (code !== (failed.length > 0 ? 1 : 0)) {
      throw new Problem(
        `${qedo} verify could not check the runs (exit code ${code}): ${text}${err.replaceAll(path, "the log")}`,
      );
    }
    return { text, failed };
  } finally {
    await rm(dir, { recursive: true, force: true });
  }
}

/** Runs a command. The code is that of the signal if one ended it. */
function execute(command: string, args: string[]): Promise<{ code: unknown; out: string; err: string }> {
  return new Promise((resolve, reject) => {
    execFile(command, args, { maxBuffer: Infinity }, (why, out, err) => {
      if (typeof why?.code === "string") {
        const text =
          "the qedo command is needed to check the runs: put it on the PATH, or name it in the environment variable QEDO";
        return reject(new Problem(`${text} (${why.message})`, { cause: why }));
      }
      resolve({ code: why ? (why.code ?? why.signal) : 0, out, err });
    });
  });
}
