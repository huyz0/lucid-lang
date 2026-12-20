/**
 * The bank checked both ways against `examples/bank.lucid`, with the `lucid`
 * command named by the LUCID environment variable (CI builds it first).
 */
import { execFileSync } from "node:child_process";
import { mkdtempSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { Tracer, forEachTest, parseTests, runTests, sinks, type Adapter, type Step } from "../src/index";
import { RacyBank, SafeBank, StrictBank, type Bank } from "./bank";

const lucid = process.env.LUCID;
const model = join(dirname(fileURLToPath(import.meta.url)), "../../../examples/bank.lucid");
const quiet = () => new Tracer(() => {});

class BankAdapter implements Adapter {
  constructor(private readonly bank: Bank) {}
  reset(init: Step) {
    this.bank.set(init.state.alice as number, init.state.bob as number);
  }
  async run(step: Step) {
    if (!(await this.bank.transfer(step.id as number))) throw new Error("transfer refused");
  }
  observe() {
    const [alice, bob] = this.bank.balances();
    return { alice, bob };
  }
}

/** `lucid verify` on a log; its exit code and output. */
function verify(log: string): [number, string] {
  const path = join(mkdtempSync(join(tmpdir(), "lucid-")), "run.log");
  writeFileSync(path, log);
  try {
    return [0, execFileSync(lucid!, ["verify", model, path], { encoding: "utf8" })];
  } catch (e) {
    const err = e as { status: number; stdout: string };
    return [err.status, err.stdout];
  }
}

describe.skipIf(!lucid)("the bank example", () => {
  // The suite body still runs when skipped, so it must not call lucid then.
  const none = '{"lucid_tests":1,"tests":[]}';
  const tests = () =>
    parseTests(lucid ? execFileSync(lucid, ["tests", model], { encoding: "utf8", stdio: ["ignore", "pipe", "ignore"] }) : none);

  describe("generated tests on the safe bank", () => {
    forEachTest(tests(), () => new BankAdapter(new SafeBank(quiet())), it);
  });

  it("generated tests find the strict bank", async () => {
    const r = await runTests(tests(), () => new BankAdapter(new StrictBank(quiet())));
    expect(r.summary).toContain("✗ test 1: step 3 (Teller[1] transfer): the code refused it: transfer refused");
  });

  async function concurrentRun(make: (t: Tracer) => Bank): Promise<[number, string]> {
    const log = sinks.memory();
    const bank = make(new Tracer(log));
    const teller = async (id: number) => {
      while (await bank.transfer(id));
    };
    await Promise.all([teller(1), teller(2)]);
    return verify(log.lines());
  }

  it("trace checking passes the safe bank", async () => {
    const [code, out] = await concurrentRun((t) => new SafeBank(t));
    expect(out).toContain("✓ the run conforms (3 events)");
    expect(code).toBe(0);
  });

  it("trace checking finds the lost update", async () => {
    const [code, out] = await concurrentRun((t) => new RacyBank(t));
    expect(code).toBe(1);
    expect(out).toContain("does not conform at");
    expect(out).toContain("the model has alice = 10, the log has 20");
  });
});
