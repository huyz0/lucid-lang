import { readFileSync } from "node:fs";
import { type Adapter, forEachTest, parseTests, type Step } from "@qedo/trace";
import { it } from "vitest";
import { Jar } from "./jar";

class OwnAdapter implements Adapter {
  private jar = new Jar();

  /** Fills the jar as the first step of the test says. */
  reset(first: Step) {
    this.jar["cookies"] = first.state.cookies as number;
    this.jar["eaten"] = first.state.eaten as number;
  }

  /** Lets a kid take a cookie, and compares the answer with the one that the test wants. */
  run(step: Step) {
    if (step.step !== "take") throw new Error(`the jar has no step ${step.step}`);
    const got = this.jar.take(step.id as number);
    const want = !step.refuse;
    if (got !== want) throw new Error(`the jar said ${got}, the model says ${want}`);
  }

  /** Looks into the jar. */
  observe() {
    return { cookies: this.jar["cookies"], eaten: this.jar["eaten"] };
  }
}

const tests = parseTests(readFileSync("tests.json", "utf8"));
forEachTest(tests, () => new OwnAdapter(), it);
