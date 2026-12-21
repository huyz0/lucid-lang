import { Tracer } from "./tracer.js";
import { memory } from "./sinks.js";

/** Replay one token from lucid schedules on a fresh shared implementation. */
export async function replay(
  token: string,
  make: (tracer: Tracer) => (actor: number) => boolean | Promise<boolean>,
): Promise<string> {
  const ids = token.split(",").map(Number);
  if (ids.length > 256 || ids.join(",") !== token || ids.some(id => !Number.isInteger(id) || id < 1 || id > ids.length)
      || new Set(ids).size !== Math.max(...ids)) {
    throw new Error("invalid schedule " + token);
  }
  const log = memory();
  const gates = new Map<number, () => void>();
  let signal: (value: number) => void;
  let fail: (error: unknown) => void;
  const checkpoint = (id: number) => new Promise<void>(resume => {
    if (!Number.isInteger(id) || id < 1) throw new Error("invalid checkpoint ID");
    gates.set(id, resume);
    signal(id);
  });
  const action = make(new Tracer(log, { run: token, checkpoint }));
  async function start(id: number) {
    try {
      if (!(await action(id))) throw new Error("action refused by actor " + id);
      signal(-id);
    } catch (error) {
      fail(error);
    }
  }
  for (const [i, id] of ids.entries()) {
    const next = new Promise<number>((resolve, reject) => { signal = resolve; fail = reject; });
    const resume = gates.get(id);
    gates.delete(id);
    if (resume) resume();
    else void start(id);
    const expected = ids.lastIndexOf(id) === i ? -id : id;
    const timer = setTimeout(() => fail(new Error("schedule " + token + " timed out at actor " + id)), 10_000);
    try {
      if (await next !== expected) throw new Error("schedule " + token + " diverged at actor " + id);
    } finally {
      clearTimeout(timer);
    }
  }
  return log.lines();
}
