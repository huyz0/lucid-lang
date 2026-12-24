/** The desk against `examples/desk.qed`, with the command that QEDO names. */
import { execFileSync } from "node:child_process";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { forEachTest, parseTests, runTests } from "../src/index";
import { Desk, Forgetful } from "./desk";
import { DeskBinding } from "./binding";

const qedo = process.env.QEDO;
const model = join(dirname(fileURLToPath(import.meta.url)), "../../../examples/desk.qed");

describe.skipIf(!qedo)("the desk example", () => {
  // The suite body still runs when skipped, so it must not call qedo then.
  const tests = () =>
    parseTests(
      qedo
        ? execFileSync(qedo, ["tests", "--negative", model], { encoding: "utf8", stdio: ["ignore", "pipe", "ignore"] })
        : '{"qedo_tests":1,"tests":[]}',
    );

  describe("generated tests on the desk", () => {
    forEachTest(tests(), () => new DeskBinding(new Desk()), it);
  });

  it("generated tests find the forgetful desk", async () => {
    const r = await runTests(tests(), () => new DeskBinding(new Forgetful()));
    expect(r.summary).toContain('(finish): expected helped = ["ana"], the code has []');
  });
});
