/** The wallet against `examples/wallet.qed`, with the command that QEDO names. */
import { execFileSync } from "node:child_process";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { forEachTest, parseTests, runTests } from "../src/index";
import { Careless, Purse } from "./wallet";
import { WalletBinding } from "./binding";

const qedo = process.env.QEDO;
const model = join(dirname(fileURLToPath(import.meta.url)), "../../../examples/wallet.qed");

describe.skipIf(!qedo)("the wallet example", () => {
  // The suite body still runs when skipped, so it must not call qedo then.
  const tests = () =>
    parseTests(
      qedo
        ? execFileSync(qedo, ["tests", "--negative", model], { encoding: "utf8", stdio: ["ignore", "pipe", "ignore"] })
        : '{"qedo_tests":1,"tests":[]}',
    );

  describe("generated tests on the purse", () => {
    forEachTest(tests(), () => new WalletBinding(new Purse()), it);
  });

  it("generated tests find the careless purse", async () => {
    const r = await runTests(tests(), () => new WalletBinding(new Careless()));
    expect(r.summary).toContain("(spend(n: 3)): refusal check failed: accepted disabled action");
  });
});
