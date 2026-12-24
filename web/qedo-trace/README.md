# @qedo/trace

Check real TypeScript code against a Qedo model (§8.5 of the spec):

- **Trace checking.** Log a step event wherever the code takes a step the model has, then run `qedo verify model.qed app.log`.
- **Generated tests.** `qedo tests model.qed -o tests.json` writes test cases; `forEachTest` turns them into vitest or jest tests, and `runTests` returns a report.

## Logging steps

```ts
import pino from "pino";
import { Tracer, sinks } from "@qedo/trace";

const tracer = new Tracer(sinks.pino(pino()));
tracer.step("transfer").actor("Teller", 1).set("alice", alice).set("bob", bob).emit();
```

Emit the event after the step's last write and before the next `await`. Later, two events can swap: a correct run may fail, and a mistake may pass. Create one tracer per run and share it: two tracers give equal numbers, which `qedo verify` refuses.

Sinks: `pino`, `winston`, `consoleJson`, `otel` (span events, read back from OTLP JSON), `jsonLines`, and `memory` for tests. Each puts the event under a `qedo` key, so `qedo verify` finds it among your other logs. `Set`s become arrays and `Map`s objects.

## Running generated tests

```ts
import { readFileSync } from "node:fs";
import { forEachTest, parseTests, type Adapter, type Step } from "@qedo/trace";

class BankAdapter implements Adapter {
  constructor(private readonly bank: Bank) {}
  reset(init: Step) { /* put the code in init.state */ }
  async run(step: Step) { /* take the step; throw if the code refuses it */ }
  observe() { return { alice: this.bank.alice, bob: this.bank.bob }; }
}

describe("bank model", () => {
  forEachTest(parseTests(readFileSync("tests.json", "utf8")), () => new BankAdapter(new Bank()), it);
});
```

One command writes the cases and the adapter, then runs the tests ([how it works](../../skills/qedo/references/conformance.md#one-command-from-model-to-result)):

```sh
qedo tests --negative bank.ts -o tests.json --bind binding.ts -- npx vitest run
```

The line needs Node 20.16, 22.3 or newer, and does not work for tests that run in a browser: Qedo cannot see there which tests passed.

`examples/bank.ts` has a correct bank, one with a lost update (trace checking finds it) and one with an off-by-one guard (the generated tests find it). Its tests need the `qedo` command in `QEDO`.
