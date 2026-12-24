/** The stand against `examples/stand.qed`, with the command that QEDO names. */
import { execFileSync } from "node:child_process";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { forEachTest, parseTests, runTests } from "../src/index";
import { Broken, Hasty, Stand } from "./stand";
import { StandBinding } from "./binding";

const qedo = process.env.QEDO;
const model = join(dirname(fileURLToPath(import.meta.url)), "../../../examples/stand.qed");

describe.skipIf(!qedo)("the stand example", () => {
  // The suite body still runs when skipped, so it must not call qedo then.
  const tests = () =>
    parseTests(
      qedo
        ? execFileSync(qedo, ["tests", "--negative", model], { encoding: "utf8", stdio: ["ignore", "pipe", "ignore"] })
        : '{"qedo_tests":1,"tests":[]}',
    );

  describe("generated tests on the stand", () => {
    forEachTest(tests(), () => new StandBinding(new Stand()), it);
  });

  it("generated tests find the stands with mistakes", async () => {
    const hasty = await runTests(tests(), () => new StandBinding(new Hasty()));
    expect(hasty.summary).toContain("(pour(n: 2)): expected cups = 2, the code has 3");
    const broken = await runTests(tests(), () => new StandBinding(new Broken()));
    expect(broken.summary).toContain("(sell): refusal check failed: Cannot read properties of undefined");
  });
});
