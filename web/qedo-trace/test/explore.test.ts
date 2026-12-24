import { chmodSync, existsSync, mkdtempSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { check, explore, verify, type ExploreOptions, type Steps, type System } from "../src/explore";
import type { Tracer } from "../src/index";

type Call = () => Steps | Promise<Steps>;
type Make = (tracer: Tracer) => System | Promise<System>;

const state = () => ({ x: 0 });
const fine = async (log = "some") => {
  if (log === "") throw new Error("the log is empty");
  return { text: "", failed: [] };
};
/** Finds these orders wrong, in the log that has them. */
const fails = (...names: string[]) => async (log: string) => {
  const failed = names.filter((name) => log.includes(`"run":"${name}"`));
  return { text: `about ${failed.join(" and ")}\n`, failed };
};

/** Logs so many steps, reaches a checkpoint and says that it took `says`. */
const steps = (tracer: Tracer, logs: number, says: Steps = logs): Call => async () => {
  for (let i = 0; i < logs; i++) tracer.step("a").emit();
  await tracer.checkpoint(0);
  return says;
};
const two = (first: (tracer: Tracer) => Call, second = first): Make => (tracer) => ({
  calls: { first: first(tracer), second: second(tracer) },
  state,
});
const good = two((t) => steps(t, 1));

async function why(make: Make, options: ExploreOptions = {}, verifier: Parameters<typeof check>[2] = fine) {
  const problem = await check(make, options, verifier).then(
    (summary) => new Error("passed: " + summary),
    (problem: Error) => problem,
  );
  return problem;
}
async function refuses(make: Make, message: string, options: ExploreOptions = {}) {
  expect((await why(make, options)).message).toContain(message);
}

it("needs something to check", async () => {
  for (const bad of [0, -1, 1.5, NaN]) {
    await refuses(good, "`max` and `sample` must be whole numbers from 1", { max: bad });
    await refuses(good, "`max` and `sample` must be whole numbers from 1", { sample: bad });
  }
  for (const timeout of [0, -1, NaN]) await refuses(good, "`timeout` must be longer than 0", { timeout });
  expect(await check(good, { timeout: Infinity }, fine)).toContain(": 6");
  await refuses(good, "set only one of", { only: "1,2,1,2", sample: 1 });
  for (const only of ["", "0,1", "1,,2", "a", "1.5"]) await refuses(good, "is not an order of calls", { only });
  await refuses(good, "the calls cannot run in the order 1,1,1,2", { only: "1,1,1,2" });
  await refuses(good, "the calls cannot run in the order 12,1", { only: "12,1" });
  await refuses(good, "the calls cannot run in the order 1,1,2", { only: "1,1,2" });
  await refuses(good, "the calls ended before the order 1,1,2,2,1 did", { only: "1,1,2,2,1" });

  for (const none of [undefined, { state }, { calls: {} }]) {
    await refuses(() => none as unknown as System, "the system needs `calls` and `state`");
  }
  await refuses(() => ({ state, calls: { a: () => true } }), "there must be two calls or more");
  await refuses(two((t) => () => t.step("a").emit()), "no call reached a checkpoint, so each ran as a whole");
  await refuses(two((t) => steps(t, 0, false)), "the code refused every call in every order, so nothing was checked");
});

it("needs the values", async () => {
  const having = (value: unknown): Make => (t) => ({ ...(good(t) as System), state: () => value as object });
  await refuses(having({}), "the state has no variables. Without the values, a lost update would look right");
  await refuses(having(new Map()), "the state has no variables");
  await refuses(having(undefined), "the state must be an object with the variables by name, not null");
  await refuses(having([1]), "the state must be an object with the variables by name, not [1]");
  await refuses(having(3), "not 3");
  expect(await check(having(new Map([["x", 1]])), {}, fine)).toContain(": 6");
  const broken = new Error("no database");
  const problem = await why((t) => ({ ...(good(t) as System), state: () => Promise.reject(broken) }));
  expect(problem.message).toBe("reading the state threw Error: no database");
  expect(problem.cause).toBe(broken);
  await refuses(
    (t) => ({ ...(good(t) as System), state: () => new Promise<object>(() => {}) }),
    "reading the state did not end within 20 ms",
    { timeout: 20 },
  );
  let reads = 0;
  await refuses(
    (t) => ({ ...(good(t) as System), state: () => (++reads === 2 ? {} : { x: 1 }) }),
    "in the order 1,1,2,2, the state has no variables",
  );
});

it("tells why the system could not be made", async () => {
  await refuses(() => Promise.reject(new Error("port in use")), "making the system threw Error: port in use");
  await refuses(() => new Promise<System>(() => {}), "making the system did not end within 20 ms", { timeout: 20 });
});

it("tries every order", async () => {
  const seen: string[] = [];
  let log = "";
  const make: Make = async (tracer) => {
    const order: number[] = [];
    const call = (id: number): Call => async () => {
      order.push(id);
      await tracer.checkpoint(9);
      order.push(id);
      tracer.step("go").actor("A", id).emit();
      if (order.length === 4) seen.push(order.join());
    };
    return { calls: { one: call(1), two: call(2) }, state: async () => ({ order: [...order] }) };
  };
  const summary = await check(make, { max: 6 }, async (text) => {
    log = text;
    return fine();
  });
  expect(summary).toBe("orders of 2 calls that follow the model: 6");
  expect(seen).toEqual(["1,1,2,2", "1,2,1,2", "1,2,2,1", "2,1,1,2", "2,1,2,1", "2,2,1,1"]);
  const lines = log.trimEnd().split("\n").map((line) => JSON.parse(line).qedo);
  expect(lines).toHaveLength(24);
  expect(lines.slice(4, 8)).toEqual([
    { init: true, state: { order: [] }, run: "1,2,1,2", seq: 0 },
    { step: "go", actor: "A", id: 1, run: "1,2,1,2", seq: 1 },
    { step: "go", actor: "A", id: 2, run: "1,2,1,2", seq: 2 },
    { end: true, state: { order: [1, 2, 1, 2] }, run: "1,2,1,2", seq: 3 },
  ]);
  await refuses(make, "there are more than 5 orders; the first 5 follow the model", { max: 5 });
  expect(await check(make, { only: " 1, 2,2,1" }, fine)).toBe(
    "orders of 2 calls that follow the model: 1, because `only` is set. The others were not tried",
  );
  const lone = two((t) => async () => (await t.checkpoint(1), t.step("a").emit()), (t) => () => t.step("a").emit());
  expect(await check(lone, {}, fine)).toBe("orders of 2 calls that follow the model: 3");
});

it("counts the steps", async () => {
  const summary = await check(two((t) => steps(t, 1), (t) => steps(t, 0, false)), {}, fine);
  expect(summary).toBe(
    "orders of 2 calls that follow the model: 6; the code refused call 2 (second) in every order" +
      "; the code refused 6 of 12 calls, and whether the model allows them was not checked",
  );
  expect(await check(two((t) => steps(t, 1), (t) => steps(t, 0, 0)), {}, fine)).toBe(summary);
  expect(await check(two((t) => steps(t, 3), (t) => steps(t, 1, true)), {}, fine)).toContain(": 6");
  const off = (says: Steps, logs: number, told: string) =>
    refuses(two((t) => steps(t, logs, says)), `in the order 1,1, call 1 (first) returned that it took ${told}. \`true\` and nothing`);
  await off(true, 0, "1 step, but it logged 0");
  await off(true, 2, "1 step, but it logged 2");
  const silent = two((t) => async () => { await t.checkpoint(1); });
  await refuses(silent, "in the order 1,1, call 1 (first) returned that it took 1 step, but it logged 0");
  await off(false, 1, "0 steps, but it logged 1");
  await off(2, 1, "2 steps, but it logged 1");
  for (const bad of [null, "yes", { ok: true }, -1, 0.5, NaN]) {
    await refuses(
      two((t) => steps(t, 1, bad as Steps)),
      `in the order 1,1, call 1 (first) must return whether it took its step, or how many it took, not ${String(bad)}`,
    );
  }
});

it("tells what a call threw", async () => {
  const oops = new Error("oops");
  for (const call of [() => { throw oops; }, () => Promise.reject(oops)]) {
    const problem = await why(two((t) => steps(t, 1), () => call));
    // The orders before that one were tried.
    expect(problem.message).toBe("in the order 1,1,2, call 2 (second) threw Error: oops");
    expect(problem.cause).toBe(oops);
  }
  await refuses(two(() => () => { throw Object.create(null); }), "call 1 (first) threw something that is no text");
});

it("tells what it found before", async () => {
  let made = 0;
  const make: Make = (t) => {
    if (++made === 4) throw new Error("port in use");
    return good(t);
  };
  const problem = await why(make, {}, fails("1,2,1,2", "1,2,2,1"));
  expect(problem.message).toBe(`2 of 3 orders fail.
In the order 1,2,2,1, where each number is a call that runs up to its next checkpoint or its end:
  1 is first
  2 is second
about 1,2,2,1
To run only this order, set \`only: "1,2,2,1"\`.
Other orders that fail: 1,2,1,2
No other orders were tried: making the system threw Error: port in use`);
  expect(problem.cause).toEqual(new Error("port in use"));
  expect((await why(good, { max: 3 }, fails("1,2,1,2"))).message).toMatch(/^1 of 3 orders fail[^]*"1,2,1,2"`\.$/);

  // Three calls have 90 orders.
  const three: Make = (t) => ({ calls: { a: steps(t, 1), b: steps(t, 1), c: steps(t, 1) }, state });
  const all = async (log: string) => {
    const failed = [...new Set([...log.matchAll(/"run":"([^"]+)"/g)].map((run) => run[1]))];
    return { text: "", failed };
  };
  expect((await why(three, {}, all)).message).toMatch(/^90 of 90 orders fail\.\nIn the order 1,1,2,2,3,3,[^]*  and 79 more$/);
  const summary = (await why(three, {}, all)).message;
  expect(summary.match(/  [1-3,]{11}(?=  )/g)).toHaveLength(9);
  expect((await why(three, { max: 11 }, all)).message).toMatch(/3(  [1-3,]+){9}$/);
  expect((await why(good, {}, async () => ({ text: "", failed: ["7"] }))).message).toContain("named a run that is not in the log");
});

it("draws orders", async () => {
  const drawn = async (seed?: number) => {
    let log = "";
    const summary = await check(good, { sample: 3, seed }, async (text) => ((log = text), fine()));
    expect(summary).toMatch(/: [1-3], from 3 random draws, not all that are possible$/);
    return log;
  };
  expect(await drawn()).toBe(await drawn(0));
  expect(new Set(await Promise.all([1, 2, 3, 4, 5].map(drawn))).size).toBeGreaterThan(1);
  const orders = (await drawn(7)).match(/"run":"[^"]+","seq":0/g);
  expect(orders!.map((run) => run.slice(7, 14))).toEqual(["1,1,2,2", "2,1,1,2", "2,2,1,1"]);
  expect(await check(good, { sample: 100 }, fine)).toContain(": 6, from 100");
});

it("needs code that repeats", async () => {
  const having = (...values: unknown[]): Make => {
    let made = 0;
    return (t) => {
      const x = values[made++ % values.length];
      return { ...(good(t) as System), state: () => ({ x }) };
    };
  };
  const other = " gave other events the second time. The code must do the same each time";
  for (const values of [[1, 2], [[1], [2]], [{ a: 1 }, { a: 2 }], [{ a: 1 }, { b: 1 }], [null, "null"]]) {
    await refuses(having(...values), other, { sample: 50 });
  }
  // A set or a map may be filled in any order.
  await check(having([[1, 2], [3]], [[3], [2, 1]]), { sample: 50 }, fine);
  await check(having({ a: 1, b: 2 }, { b: 2, a: 1 }), { sample: 50 }, fine);

  let made = 0;
  await refuses(
    (t) => {
      const more = ++made % 2 === 0;
      return two(() => async () => {
        await t.checkpoint(1);
        if (more) await t.checkpoint(1);
        t.step("a").emit();
      })(t);
    },
    "the same order of calls did not end or stop at the same places twice",
  );
});

it("gives up when a call does not go on", async () => {
  let held = false;
  const lock = two((t) => async () => {
    while (held) await new Promise((resolve) => setTimeout(resolve, 1));
    held = true;
    await t.checkpoint(1);
    held = false;
    t.step("a").emit();
  });
  await refuses(
    lock,
    "in the order 1,2, call 2 (second) did not go on within 30 ms. It may wait for a lock that another call holds at a checkpoint",
    { timeout: 30, only: "1,2,1,2" },
  );
  const loops = (times: number) => two((t) => async () => {
    for (let i = 0; i < times; i++) await t.checkpoint(1);
    t.step("a").emit();
  });
  await refuses(loops(101), "call 1 (first) reached more than 100 checkpoints. If it waits for another call in a loop");
  expect(await check(loops(100), { sample: 1 }, fine)).toContain(": 1, from");
});

it("leaves stopped calls alone", async () => {
  let cleaned = false;
  const make = two(
    (t) => async () => {
      try {
        await t.checkpoint(1);
      } finally {
        cleaned = true;
      }
    },
    () => () => { throw new Error("oops"); },
  );
  await refuses(make, "in the order 1,2, call 2", { only: "1,2,1" });
  await new Promise((resolve) => setTimeout(resolve, 5));
  expect(cleaned).toBe(false);
});

it("sees calls that do not wait", async () => {
  const tick = () => new Promise((resolve) => setTimeout(resolve, 2));
  const early = /in the order [12,]+, call [12] went on while it was not its turn\. Write `await` before every/;
  const calls: ((tracer: Tracer) => Call)[] = [
    // No await before the checkpoint.
    (t) => () => (void t.checkpoint(1), t.step("a").emit()),
    (t) => async () => { void t.checkpoint(1); await tick(); t.step("a").emit(); },
    (t) => async () => { void t.checkpoint(1); await tick(); throw new Error("oops"); },
    // Two parts at the same time.
    (t) => async () => { await Promise.all([t.checkpoint(1), t.checkpoint(1)]); t.step("a").emit(); },
    (t) => async () => { await Promise.all([t.checkpoint(1), tick().then(() => t.checkpoint(1))]); t.step("a").emit(); },
    // A part that goes on when the call is at a checkpoint or has returned.
    (t) => async () => { void tick().then(() => t.step("a").emit()); await t.checkpoint(1); await tick(); await tick(); },
  ];
  for (const call of calls) {
    const slow = (t: Tracer): Call => async () => { await tick(); await tick(); await tick(); await t.checkpoint(2); t.step("a").emit(); };
    expect((await why(two(call, slow), { only: "1,2,2,1" })).message).toMatch(early);
  }
  const lost = two((t) => async () => { t.step("a").emit(); await t.checkpoint(1); void Promise.resolve().then(() => t.checkpoint(1)); });
  await refuses(lost, "went on while it was not its turn");
  // The same right after the call has returned.
  const after = two((t) => async () => { t.step("a").emit(); await t.checkpoint(1); setImmediate(() => void t.checkpoint(1)); });
  await refuses(after, "in the order 1,1, call 1 went on while it was not its turn");

  // It goes on while the final state is read.
  const slowState: Make = (t) => ({
    ...(two((t) => async () => { await t.checkpoint(1); t.step("a").emit(); void tick().then(() => t.checkpoint(1)); }, (t) => steps(t, 1))(t) as System),
    state: async () => (await tick(), await tick(), await tick(), { x: 1 }),
  });
  await refuses(slowState, "in the order 1,1,2,2, call 1 went on while it was not its turn", { only: "1,1,2,2" });

  // The state waits for what a call left behind.
  const flush: Make = (t) => {
    const pending: Promise<void>[] = [];
    const call = () => { t.step("a").emit(); pending.push(tick().then(() => t.checkpoint(1))); };
    return { calls: { a: call, b: steps(t, 1) }, state: async () => (await Promise.all(pending), { x: 1 }) };
  };
  await refuses(flush, "in the order 1,2,2, call 1 went on while it was not its turn");

  // It goes on when its order is over, or even all are.
  for (const leaves of [(t: Tracer) => t.checkpoint(1), (t: Tracer) => t.step("late").emit()]) {
    const left = two((t) => async () => { t.step("a").emit(); await t.checkpoint(1); void tick().then(() => leaves(t)); });
    const slow = async () => { await tick(); await tick(); return fine(); };
    const problem = await why(left, { only: "1,1,2,2" }, slow);
    expect(problem.message).toMatch(/^after the order 1,1,2,2, call 1 went on while it was not its turn/);
  }

  // Its event comes when the state is read.
  const late: Make = (t) => {
    let emit = () => {};
    const call = steps(t, 1);
    return { calls: { a: call, b: call }, state: () => (emit(), (emit = () => t.step("late").emit()), { x: 1 }) };
  };
  await refuses(late, "in the order 1,1,2,2, an event was logged after the calls had returned");
  await refuses((t) => (t.step("a").emit(), good(t)), "the code logged an event before its first call");
});

it("refuses the tracer of an earlier order", async () => {
  for (const use of [(t: Tracer) => t.checkpoint(1), (t: Tracer) => t.step("a").emit()]) {
    let kept: Tracer | undefined;
    const make = two((t) => async () => { await t.checkpoint(1); await use(kept!); }, (t) => steps(t, 0, false));
    const told = "the code used the tracer of an earlier order. Make a new system with the new tracer each time";
    const once: Make = (t) => (kept ? make(t) : ((kept = t), good(t)));
    await refuses(once, `in the order 1,2,1, ${told}`);
  }
  let old: Tracer | undefined;
  const made = why(async (t) => {
    await old?.checkpoint(1);
    old = t;
    return good(t);
  });
  expect((await made).message).toMatch(/^the code used the tracer of an earlier order/);
});

it("refuses code that no call started", async () => {
  const make: Make = async (t) => {
    let queue: (() => void)[] = [];
    void (async () => {
      for (;;) {
        await new Promise<void>((resolve) => queue.push(resolve));
        await t.checkpoint(1);
      }
    })();
    const wake: Call = async () => {
      queue.forEach((go) => go());
      queue = [];
      await new Promise((resolve) => setTimeout(resolve, 2));
      return true;
    };
    return { calls: { a: wake, b: wake }, state };
  };
  await refuses(make, "in the order 1, code that no call started reached a checkpoint, such as");
  // The connection is opened to read the state, and used by the calls.
  const lazy: Make = (t) => {
    let queue: (() => void)[] = [];
    const open = async () => {
      for (;;) {
        await new Promise<void>((resolve) => (queue = [resolve]));
        await t.checkpoint(1);
      }
    };
    const call: Call = async () => {
      queue.forEach((go) => go());
      await new Promise((resolve) => setTimeout(resolve, 2));
      return true;
    };
    return { calls: { a: call, b: call }, state: () => (void open(), { x: 1 }) };
  };
  await refuses(lazy, "in the order 1, code that no call started reached a checkpoint, such as");
  // A worker of the system goes on while the state is read.
  const worker: Make = (t) => {
    const call: Call = async () => {
      await t.checkpoint(1);
      t.step("a").emit();
      go();
    };
    let go = () => {};
    void new Promise<void>((resolve) => (go = resolve)).then(async () => {
      await new Promise((resolve) => setTimeout(resolve, 5));
      await t.checkpoint(1);
    });
    let reads = 0;
    const state = async () => (++reads === 2 && (await new Promise((resolve) => setTimeout(resolve, 50))), { x: 1 });
    return { calls: { a: call, b: call }, state };
  };
  await refuses(worker, "in the order 1,1,2,2, code that no call started reached a checkpoint, such as");
  // One that the first read of the state started goes on in the last one.
  const lateWorker: Make = (t) => {
    let reads = 0;
    let go = () => {};
    const call: Call = async () => (await t.checkpoint(1), t.step("a").emit());
    const work = async () => { await new Promise<void>((resolve) => (go = resolve)); await t.checkpoint(1); };
    const state = async () => {
      if (++reads === 1) void work();
      else go();
      await new Promise((resolve) => setTimeout(resolve, 5));
      return { x: 1 };
    };
    return { calls: { a: call, b: call }, state };
  };
  await refuses(lateWorker, "in the order 1,1,2,2, code that no call started reached a checkpoint, such as");
  // One logs when the order is over.
  const logger: Make = (t) => {
    let reads = 0;
    let go = () => {};
    void new Promise<void>((resolve) => (go = resolve)).then(async () => {
      await new Promise((resolve) => setTimeout(resolve, 2));
      t.step("late").emit();
    });
    return { ...(good(t) as System), state: () => (++reads === 2 && go(), { x: 1 }) };
  };
  const slow = async () => { await new Promise((resolve) => setTimeout(resolve, 20)); return fine(); };
  expect((await why(logger, { only: "1,1,2,2" }, slow)).message).toBe(
    "after the order 1,1,2,2, code that no call started logged a step while no call was running. A call must wait for its steps",
  );
  // An endless loop does not keep Node busy.
  const loop: Make = (t) => {
    void (async () => { for (;;) await t.checkpoint(1); })();
    return good(t);
  };
  await refuses(loop, "code that no call started reached a checkpoint, such as");
  // One before the first call or in the state does nothing.
  const quiet: Make = async (t) => {
    await t.checkpoint(1);
    return { ...(good(t) as System), state: async () => (await t.checkpoint(1), { x: 1 }) };
  };
  expect(await check(quiet, {}, fine)).toContain(": 6");
});

it("works with fake timers", async () => {
  vi.useFakeTimers();
  try {
    expect(await check(good, {}, fine)).toContain(": 6");
  } finally {
    vi.useRealTimers();
  }
});

it.skipIf(process.platform === "win32")("prints or throws what the command found", async () => {
  const dir = mkdtempSync(join(tmpdir(), "qedo-"));
  const command = join(dir, "qedo");
  // Finds the order that the file model names wrong.
  writeFileSync(command, `#!/bin/sh\ngrep -q "\\"$3\\"" "$4" || exit 0\necho "  ✗ run \\"$3\\" does not"\nexit 1\n`);
  chmodSync(command, 0o755);
  const log = vi.spyOn(console, "log").mockImplementation(() => {});
  vi.stubEnv("QEDO", command);
  try {
    await explore("m.qed", good);
    expect(log.mock.calls).toEqual([["explore m.qed: orders of 2 calls that follow the model: 6"]]);
    await expect(explore("1,2,1,2", good)).rejects.toThrow(/^explore: 1 of 6 orders fail\./);
    const oops = new Error("oops");
    const broken = explore("m.qed", () => Promise.reject(oops));
    await expect(broken).rejects.toMatchObject({ message: "explore: making the system threw Error: oops", cause: oops });
    vi.stubEnv("QEDO", "");
    vi.stubEnv("PATH", dir);
    writeFileSync(command, "#!/bin/sh\nexit 7\n");
    await expect(explore("m.qed", good)).rejects.toThrow("explore: qedo verify could not check the runs (exit code 7)");
  } finally {
    vi.unstubAllEnvs();
    log.mockRestore();
  }
});

/** An answer that is not one is never a pass. */
it.skipIf(process.platform === "win32")("doubts the command", async () => {
  const command = join(mkdtempSync(join(tmpdir(), "qedo-")), "qedo");
  const run = (script: string) => {
    writeFileSync(command, `#!/bin/sh\n${script}\n`);
    chmodSync(command, 0o755);
    return verify(command, "m.qed", "M", "a log");
  };
  const wrong = "echo '  ✗ run \"1,2\" does not conform'; ";
  const unknown = "echo '  ? run \"2\" could not be checked'; ";
  expect((await run("exit 0")).failed).toEqual([]);
  expect((await run("echo '  ✓ run \"1\" conforms'")).failed).toEqual([]);
  expect((await run(wrong + "exit 1")).failed).toEqual(["1,2"]);
  expect((await run(unknown + "exit 1")).failed).toEqual(["2"]);
  expect((await run(unknown + wrong + "exit 1")).failed).toEqual(["1,2"]);
  const could = `${command} verify could not check the runs (exit code `;
  await expect(run(wrong + "exit 0")).rejects.toThrow(could + "0)");
  await expect(run(wrong + "exit 3")).rejects.toThrow(could + "3)");
  await expect(run(wrong + "kill -9 $$")).rejects.toThrow(could + "SIGKILL)");
  await expect(run("echo $6 $4 >&2; exit 1")).rejects.toThrow(could + "1): M the log\n");
  // The command reads the log, and its file is gone afterwards.
  const seen = await run('echo $1 $2 $3 $5 $6; cat "$4"; echo; echo "$4"');
  expect(seen.text).toBe("verify --complete m.qed --model M\na log\nthe log\n");
  const folder = (await run('dirname "$4"')).text.trim();
  expect(folder).toContain("qedo-explore-");
  expect(existsSync(folder)).toBe(false);
  await expect(verify("/no/such/qedo", "m.qed", undefined, "")).rejects.toMatchObject({
    message: expect.stringContaining("the qedo command is needed to check the runs"),
    cause: { code: "ENOENT" },
  });
});
