/**
 * The bank checked both ways against the inline model in `bank.ts`, with the `qedo`
 * command named by the QEDO environment variable (CI builds it first).
 */
import { execFileSync } from "node:child_process";
import { mkdtempSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { Tracer, forEachTest, parseTests, runTests, replay } from "../src/index";
import { explore } from "../src/explore";
import { BankBinding } from "./binding";
import { RacyBank } from "./racy-bank";
import { SafeBank, StrictBank, type Bank } from "./bank";

const qedo = process.env.QEDO;
const model = join(dirname(fileURLToPath(import.meta.url)), "bank.ts");
const quiet = () => new Tracer(() => {});

/** `qedo verify` on a log; its exit code and output. */
function verify(log: string): [number, string] {
  const path = join(mkdtempSync(join(tmpdir(), "qedo-")), "run.log");
  writeFileSync(path, log);
  try {
    return [0, execFileSync(qedo!, ["verify", model, path], { encoding: "utf8" })];
  } catch (e) {
    const err = e as { status: number; stdout: string };
    return [err.status, err.stdout];
  }
}

describe.skipIf(!qedo)("the bank example", () => {
  // The suite body still runs when skipped, so it must not call qedo then.
  const none = '{"qedo_tests":1,"tests":[]}';
  const tests = () =>
    parseTests(qedo ? execFileSync(qedo, ["tests", "--negative", model], { encoding: "utf8", stdio: ["ignore", "pipe", "ignore"] }) : none);

  describe("generated tests on the safe bank", () => {
    forEachTest(tests(), () => new BankBinding(new SafeBank(quiet())), it);
  });

  it("rejects a successful disabled transfer", async () => {
    class Permissive extends SafeBank {
      override async transfer(teller: number) {
        await super.transfer(teller);
        return true;
      }
    }
    const r = await runTests(tests(), () => new BankBinding(new Permissive(quiet())));
    expect(r.summary).toContain("accepted disabled action");
  });

  it("generated tests find the strict bank", async () => {
    const r = await runTests(tests(), () => new BankBinding(new StrictBank(quiet())));
    expect(r.summary).toContain("✗ test 1: step 3 (Teller[1] transfer): the code refused it: refused enabled action");
  });

  const tellers = (newBank: (tracer: Tracer) => Bank) => (tracer: Tracer) => {
    const bank = newBank(tracer);
    return {
      calls: { "Teller 1": () => bank.transfer(1), "Teller 2": () => bank.transfer(2) },
      state: () => {
        const [alice, bob] = bank.balances();
        return { alice, bob };
      },
    };
  };

  it("explore finds no order that loses a transfer", async () => {
    const log = vi.spyOn(console, "log").mockImplementation(() => {});
    try {
      await explore(model, tellers((t) => new SafeBank(t)));
      expect(log.mock.calls).toEqual([[`explore ${model}: orders of 2 calls that follow the model: 6`]]);
    } finally {
      log.mockRestore();
    }
  });

  it("explore finds the lost update", async () => {
    const lost = explore(model, tellers((t) => new RacyBank(t)));
    await expect(lost).rejects.toThrow(`explore: 4 of 6 orders fail.
In the order 1,2,2,1, where each number is a call that runs up to its next checkpoint or its end:
  1 is Teller 1
  2 is Teller 2
Bank: 1 run checked, 1 failed
  ✗ run "1,2,2,1" does not conform at the log line 3: Teller[1] transfer
`);
    await expect(lost).rejects.toThrow("after this step the model has alice = 10, the log has 20");
    await expect(lost).rejects.toThrow("Other orders that fail: 1,2,1,2  2,1,1,2  2,1,2,1");
    const missing = explore("no-such.qed", tellers((t) => new SafeBank(t)), { model: "Bank" });
    await expect(missing).rejects.toThrow("(exit code 2): no-such.qed: ");
  });

  it("explores both banks and reproduces a discovered lost update", async () => {
    const plans = execFileSync(qedo!, ["schedules", model, "--action", "Teller.transfer"],
      { encoding: "utf8" }).trim().split(/\s+/);
    expect(plans).toHaveLength(6);
    const failures = new Map<string, string>();
    const execute = (plan: string, buggy: boolean) => replay(plan, tracer => {
      const bank = buggy ? new RacyBank(tracer) : new SafeBank(tracer);
      return id => bank.transfer(id);
    });
    for (const plan of plans) {
      for (const buggy of [false, true]) {
        const log = await execute(plan, buggy);
        const [code, out] = verify(log);
        if (code === 0) {
          expect(out).toContain("conforms (2 events)");
        } else {
          expect(code).toBe(1);
          expect(buggy).toBe(true);
          expect(out).toContain("the model has alice = 10, the log has 20");
          failures.set(plan, log);
        }
      }
    }
    expect(failures.size).toBe(4);
    const [plan, log] = Array.from(failures)[0];
    expect(await execute(plan, true)).toBe(log);
    const dir = process.env.QEDO_REPLAY_DIR;
    if (dir) writeFileSync(join(dir, "ts.log"), log, { flag: "wx" });
  });
});

it("opens and closes independent accounts around transfers", async () => {
  class Inspectable extends SafeBank {
    get accounts() { return this.book.accounts; }
  }
  const b = new Inspectable(quiet());
  expect(b.openAccount(3.5)).toBe(false);
  expect(b.closeAccount(2)).toBe(false);
  expect(b.openAccount(17)).toBe(true);
  expect(b.openAccount(42)).toBe(true);
  expect(await b.transfer(2)).toBe(true);
  const old = b.accounts.get(17)!;
  old.balance = 5;
  expect(b.openAccount(17)).toBe(false);
  expect(b.closeAccount(17)).toBe(false);
  expect(b.accounts.get(17)).toBe(old);
  old.balance = 0;
  expect(b.closeAccount(17)).toBe(true);
  expect(b.accounts.has(17)).toBe(false);
  expect(b.closeAccount(17)).toBe(false);
  expect(b.openAccount(17)).toBe(true);
  old.balance = 99;
  expect(b.accounts.get(17)!.balance).toBe(0);
  expect(b.closeAccount(42)).toBe(true);
  expect(await b.transfer(1)).toBe(true);
  expect(b.balances()).toEqual([10, 20]);
});

it("transfers between runtime accounts", async () => {
  const b = new SafeBank(quiet());
  expect(b.openAccount(17) && b.openAccount(42)).toBe(true);
  expect(await b.transferBetween(1, 1, 17, 20)).toBe(true);
  expect(await b.transferBetween(2, 17, 42, 7)).toBe(true);
  for (const [to, amount] of [[17, 1], [42, 14], [42, -1], [42, 0.5], [99, 1]]) {
    expect(await b.transferBetween(1, 17, to, amount)).toBe(false);
  }
  expect(b.closeAccount(17)).toBe(false);
  expect([b.balanceOf(17), b.balanceOf(42)]).toEqual([13, 7]);
  expect(await b.transferBetween(1, 17, 42, 13) && b.closeAccount(17)).toBe(true);
  expect(b.balanceOf(17)).toBeUndefined();
});

it("revalidates both accounts after a concurrent map change", async () => {
  for (const change of ["replace", "remove", "insert", "other", "spend"]) {
    await replay(change === "spend" ? "1,2,1,2" : "1,2,1", tracer => {
      const b = new SafeBank(tracer);
      if (change !== "insert") b.openAccount(42);
      return async id => {
        if (id === 2) {
          switch (change) {
            case "replace": return b.closeAccount(42) && b.openAccount(42);
            case "remove": return b.closeAccount(42);
            case "insert": return b.openAccount(42);
            case "other": return b.openAccount(99);
            default: return !(await b.transferBetween(2, 1, 42, 20)) &&
              b.balanceOf(1) === 10 && b.balanceOf(42) === 20;
          }
        }
        const ok = change === "other" || change === "spend";
        return await b.transferBetween(1, 1, 42, 20) === ok &&
          b.balanceOf(1) === (ok ? 10 : 30) &&
          b.balanceOf(42) === (change === "remove" ? undefined : ok ? 20 : 0);
      };
    });
  }
});
