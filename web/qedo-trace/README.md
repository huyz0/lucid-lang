# @qedo/trace

`@qedo/trace` connects a program in TypeScript or JavaScript with a [Qedo](https://huyz0.github.io/qedo/) model. It has three parts:

| You want to… | Use |
| --- | --- |
| compare what your program really did with the model | [`Tracer`](#logging-steps), and then `qedo verify` |
| find mistakes that show only when the timing is bad | [`explore`](#finding-a-race) |
| run the tests that Qedo writes from the model | [an adapter](#running-generated-tests), and `qedo tests` |

The examples are about a jar of cookies. If this is new to you, the lessons
[Generate tests](https://huyz0.github.io/qedo/docs/connect/generate-tests/) and [Check real runs from logs](https://huyz0.github.io/qedo/docs/connect/logs/) do all of it
step by step. [Checking real code](https://huyz0.github.io/qedo/docs/real-code/) explains the events, the options and the answers. They are the same in every language.

## Add it to your project

The package is not in the npm registry yet. Clone the repository beside your project, and build the package once:

```sh
git clone https://github.com/huyz0/qedo ../qedo
(cd ../qedo/web && npm ci && npm run build -w qedo-trace)
npm install --save-dev ../qedo/web/qedo-trace
```

`--save-dev` is for tests. If your program itself writes events, leave it out. The tests also need the command `qedo` on your `PATH`, or its place in the environment variable `QEDO`.

## Logging steps

This jar writes an event each time when a kid takes a cookie:

```ts
const diary = new Tracer(sinks.jsonLines((line) => process.stdout.write(line)));
diary.init().set("cookies", 3).set("eaten", 0).emit();

// Inside of take, before the next await:
this.cookies--;
this.eaten++;
this.diary.step("take").actor("Kid", kid).set("cookies", this.cookies).set("eaten", this.eaten).emit();

// When all kids are done:
diary.end().set("cookies", jar.cookies).set("eaten", jar.eaten).emit();
```

| Part | What it does |
| --- | --- |
| `new Tracer(sink)` | makes a tracer, which writes the events and counts them |
| `init()`, `step("take")`, `end()` | begins an event: the start, a step with the name from the model, or the end |
| `actor("Kid", 1)` | says who did it, here `Kid[1]`. For `actor Kid in Names`, write the name. For an actor without copies, write `actor("Grandma")`. |
| `set("cookies", 2)` | adds a value from after the step, with its name in the model |
| `emit()` | writes the event. Without it, nothing happens. |
| `new Tracer(sink, { run: "monday" })` | gives its events the name of a run, if one log holds several |

**Write the event after the last change, and before the next `await`.** Later, two events can change places. Then Qedo
complains about a program that is right, or says yes to one that is wrong.

**Make one tracer for each run, and share it.** Two tracers would use the same numbers, and `qedo verify` refuses such a log.

Then compare the log with the model:

```sh
qedo verify cookie-jar.qed party.log
```

### Where the events go

A **sink** is the place where the tracer writes:

| Sink | Where the events go |
| --- | --- |
| `sinks.pino(logger)`, `sinks.winston(logger)` | into your normal log, which must write JSON |
| `sinks.consoleJson()` | to `console.log` |
| `sinks.jsonLines(write)` | one line of JSON for each event, to a function that writes text |
| `sinks.otel(getSpan)` | into the current span of OpenTelemetry. `getSpan` returns it. `qedo verify` reads the log in OTLP JSON. |
| `sinks.memory()` | into memory, for a test. `lines()` returns them as a log. |
| a function of your own | It takes the event as an object. It comes without the name `qedo`, so write `{ qedo: event }`. |

A `Set` fits a `set` in the model, and a `Map` or an object fits a `map`.

## Finding a race

A **race** is a mistake that shows only when the timing is bad. `explore` runs the calls in every order in which they can get in each
other's way, and compares each run with the model:

```ts title="race.test.ts"
import type { Tracer } from "@qedo/trace";
import { explore } from "@qedo/trace/explore";
import { it } from "vitest";

class SharedJar {
  cookies = 3;
  eaten = 0;
  diary: Tracer;

  constructor(diary: Tracer) {
    this.diary = diary;
  }

  async take(kid: number): Promise<boolean> {
    await this.diary.checkpoint(kid); // Somebody else may come in here.
    const seen = this.cookies;
    if (seen === 0) return false;
    this.cookies = seen - 1;
    this.eaten++;
    const { cookies, eaten } = this;
    this.diary.step("take").actor("Kid", kid).set("cookies", cookies).set("eaten", eaten).emit();
    return true;
  }
}

it("lets two kids take at once", async () => {
  await explore("cookie-jar.qed", (diary) => {
    const jar = new SharedJar(diary);
    return {
      calls: { "Kid 1": () => jar.take(1), "Kid 2": () => jar.take(2) },
      state: () => ({ cookies: jar.cookies, eaten: jar.eaten }),
    };
  });
});
```

The checkpoint is a line in your own code, here in `take`. It marks a place where another call may come in. The rest is the test. These are its parts:

| Part | What it is |
| --- | --- |
| `"cookie-jar.qed"` | the model |
| the function | makes a new jar for each order, with the tracer that it gets. It can be `async`. |
| `calls` | the calls that happen at the same time. The model needs a copy of the actor for each. |
| `state` | returns every variable of the model. If you leave one out, a mistake in it can stay hidden. |

Rules for the checkpoints:

- **Between two checkpoints, a call runs alone.** So a race shows only if a checkpoint stands where it happens.
- Put one next to each `await` where another call may come in. **Watch out:** the checkpoint is an `await` itself. In a place where your code has none, it would make a race that was not there.
- Never put one inside of a lock.
- The number in it is only for you. With another tracer, a checkpoint only waits for a moment.

Rules for the code:

- It must do the same each time. So it cannot depend on the clock, on random numbers, or on anything that is left over from the order before, such as a variable of a module or a row in a database.
- Write `await` before `explore`, or return it. Otherwise the test passes before the orders ran.
- A call returns `true` or nothing if it took one step, `false` if your code said no, and a number if it took several steps. An error that it throws fails the test, so catch those that mean no.
- A call cannot wait for another call, such as for something in a queue. Only one runs at a time, so it would wait for ever.
- A call must await everything that it starts. Its parts that run at the same time, as in a `Promise.all`, must not come to a checkpoint.
- Open connections and workers in the function that makes the jar, not in a call.
- Call your code directly, and not through a server in the same test. What the server does belongs to no call.

### When it fails

A failure shows one order, such as `1,2,2,1`, and the steps up to the mistake. To run only this order again, write `{ only: "1,2,2,1" }` as the last argument.
Remove that when the race is gone.

The test also fails if it could not be sure: a call took a step without an event, a checkpoint stood inside of a lock,
no call came to a checkpoint, or there were more than 1000 orders. It does not find a call that got a no although the model allows
it. For that, use [generated tests](#running-generated-tests).

These are all options:

| Option | What it does |
| --- | --- |
| `only: "1,2,2,1"` | runs one order |
| `max: 5000` | allows more orders than 1000 |
| `sample: 200` | tries 200 random orders instead of all, for tests with very many |
| `seed: 7` | chooses other random orders |
| `timeout: 4000` | how many milliseconds a call may take between two checkpoints. Without it, 2000. Keep it shorter than the limit of your test runner. Vitest and Jest stop a test after 5000. |
| `model: "Jar"` | chooses a model, if the file has several |

`explore` prints how many orders ran, and which calls got a no. Vitest hides this from coding agents, unless they add `--reporter=default`.
If a test with many orders takes longer than your test runner allows, raise that limit.

`explore` needs Node.js. It does not work in a browser.

## Running generated tests

Qedo writes the tests into a file:

```sh
qedo tests --negative cookie-jar.qed -o tests.json
```

An **adapter** tells them how to use your code. [`qedo bind`](https://huyz0.github.io/qedo/docs/connect/bind/) can write it for you. This one is written by hand, in `own-adapter.test.ts`:

```ts title="own-adapter.test.ts"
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
```

| Part | What it does |
| --- | --- |
| `reset` | puts your code into the state in which the test starts |
| `run` | lets your code take one step. It throws an error if your code did not give the answer that the test wants. It can be `async`. |
| `observe` | returns the values, with their names in the model. Values that you leave out are not compared. |
| `parseTests`, `forEachTest` | read the text of the file, and run each test with `it` of Vitest or Jest |

What a test gives to `run` is a step:

| Part of the step | What it holds |
| --- | --- |
| `step.step` | the name of the action, here `take` |
| `step.actor` | the name of the actor, here `Kid` |
| `step.id` | the number of the copy, or its name for `actor Kid in Names` |
| `arg(step, "n")` | what stands in the parentheses of the action. A `take(n: 1..2)` has an `n`. |
| `step.state` | all values that the model has after this step |
| `step.refuse` | true if your code must say no here. These steps come from `--negative`. |
| `step.open` | true if the model allows several results here. Make your code take the one in the test. |
| `who(step)` | who it is, as the model writes it: `Kid[1]` |

Each test gets a new adapter, so that it starts with a new jar. If you want a report and no tests of Vitest or Jest, use `runTests`.

If a step is `open` and your code takes another result, its test fails with `the model allows other outcomes here`, although the code may be right. For such code, [log the steps](#logging-steps) and let `qedo verify` compare.

The option `record` also writes the values of your code in each test into a log. A wrong yes or no is not in that log, only in the result of the test.

If a test fails, it names the step and the difference:

```text
step 1 (Kid[1] take): expected cookies = 2, the code has 3
```

### Everything in one command

This writes the tests and the adapter, and then runs them. [One command from model to result](https://huyz0.github.io/qedo/docs/real-code/#one-command-from-model-to-result) explains it.
You also need [one small test](https://huyz0.github.io/qedo/docs/connect/generate-tests/#run-them) that uses the new adapter.

```sh
qedo tests --negative cookie-jar.qed -o tests.json --bind binding.ts -- npx vitest run
```

This needs Node.js 20.16, 22.3 or newer. It does not work for tests that run in a browser, because Qedo cannot see there which tests passed.

## Examples

- [`examples/cookie-jar/typescript`](../../examples/cookie-jar/typescript) has the code on this page.
- [`examples/bank.ts`](examples/bank.ts) has a bank that is right, one with a race that a log shows, and one with a wrong comparison that the generated tests find.
