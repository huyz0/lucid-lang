# @qedo/trace

Check real TypeScript code against a Qedo model (§8.5 of the spec):

- **Trace checking.** Log a step event wherever the code takes a step the model has, then run `qedo verify model.qed app.log`.
- **Finding races.** `explore` runs calls that happen at the same time in every order and checks each run.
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

## Finding a race

Other calls run whenever one waits at an `await`. `explore` runs calls that happen at the same time in every order, and checks each run against the model:

```ts
import { explore } from "@qedo/trace/explore";

it("no order loses a transfer", async () => {
  await explore("bank.qed", (tracer) => {
    const bank = new Bank(tracer); // logs its steps with the tracer
    return {
      calls: {
        "Teller 1": () => bank.transfer(1),
        "Teller 2": () => bank.transfer(2),
      },
      state: () => ({ alice: bank.alice, bob: bank.bob }),
    };
  });
});
```

Always `await` it (or return it): without that, the test passes before the orders ran.

In the code, write `await tracer.checkpoint(id)` next to each `await` where another call may come in between, but not while the call holds a lock. Between two checkpoints a call runs alone, so a race shows only if a checkpoint is where it happens. `explore` ignores the number. With any other tracer a checkpoint does nothing but yield for a moment.

A call returns `true` (or nothing) if it took its step, and `false` if the code refused. If it takes several steps, it returns how many. It must have logged that many. An error that a call throws fails the test, so catch the ones that mean "refused". The state returns every variable of the model, read from the code: without one, a lost update could look right.

The test fails with one order that breaks the model and the steps up to there. It also fails if it could not try the orders or trust the logs: a call that succeeded without logging its step, a checkpoint inside a lock, more than `max` orders (1000), no checkpoint at all. It does not check whether a call that was refused should have been allowed.

The code must do the same each time: it cannot depend on clocks, random numbers or anything that outlives one order, such as a variable of a module or a row in a database. Make those new for each order: the function that makes the system may be `async`.

Calls that wait for each other, such as a producer and a consumer of a queue, cannot be explored. A call must await everything that it starts, and its parts that run at the same time, such as in a `Promise.all`, must not reach a checkpoint. The test fails with a message when they do. A connection or worker that a call opens stays a part of that call, also when other calls use it, so open it when the system is made. Call your code directly, not through a server in the same test: what a server runs for a request belongs to no call. Work that goes on after the last order has ended may be missed.

A failure names an order to run alone: pass `{ only: "1,2,2,1" }` as the last argument. Remove it when the race is fixed. Other options are `max`, `sample` (this many random orders), `seed`, `model` and `timeout` (2000 ms between two checkpoints). `explore` prints how many orders ran and which calls were refused. Vitest hides this from coding agents, unless they add `--reporter=default`. `explore` needs Node, and the `qedo` command on the `PATH` or in `QEDO`. If a test with many orders takes longer than your test runner allows, raise that limit.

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
