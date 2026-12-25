# Qedo for Go

`github.com/huyz0/qedo/libs/go` connects a program in Go with a [Qedo](https://huyz0.github.io/qedo/) model. It has three parts:

| You want to… | Use |
| --- | --- |
| compare what your program really did with the model | [`Tracer`](#logging-steps), and then `qedo verify` |
| find mistakes that show only when the timing is bad | [`Explore`](#finding-a-race) |
| run the tests that Qedo writes from the model | [an adapter](#running-generated-tests), and `qedo tests` |

The examples are about a jar of cookies. If this is new to you, the lessons
[Generate tests](https://huyz0.github.io/qedo/docs/connect/generate-tests/) and [Check real runs from logs](https://huyz0.github.io/qedo/docs/connect/logs/) do all of it
step by step. [Checking real code](https://huyz0.github.io/qedo/docs/real-code/) explains the events, the options and the answers. They are the same in every language.

## Add it to your project

```sh
go get github.com/huyz0/qedo/libs/go@main
```

The tests also need the command `qedo` on your `PATH`, or its place in the environment variable `QEDO`.

## Logging steps

This jar writes an event each time when a kid takes a cookie:

```go
diary := qedo.NewTracer(qedo.NewJSONLines(os.Stdout))
diary.Init().Set("cookies", 3).Set("eaten", 0).Emit()

// Inside of Take, while the kid has the lock:
j.cookies--
j.eaten++
j.diary.Step("take").Actor("Kid", kid).Set("cookies", j.cookies).Set("eaten", j.eaten).Emit()

// When all kids are done:
diary.End().Set("cookies", j.cookies).Set("eaten", j.eaten).Emit()
```

| Part | What it does |
| --- | --- |
| `NewTracer(sink)` | makes a tracer, which writes the events and counts them |
| `Init()`, `Step("take")`, `End()` | begins an event: the start, a step with the name from the model, or the end |
| `Actor("Kid", 1)` | says who did it, here `Kid[1]`. For `actor Kid in Names`, write the name. For an actor without copies, write `Single("Grandma")`. |
| `Set("cookies", 2)` | adds a value from after the step, with its name in the model |
| `Emit()` | writes the event. Without it, nothing happens. |
| `WithRun("monday")` | gives a tracer whose events carry the name of a run, if one log holds several |

**Write the event after the last change, and before you let go of the lock.** Later, two events can change places. Then Qedo
complains about a program that is right, or says yes to one that is wrong.

**Make one tracer for each run, and share it between all goroutines.** Two tracers would use the same numbers, and `qedo verify` refuses such a log.

Then compare the log with the model:

```sh
qedo verify cookie-jar.qed party.log
```

### Where the events go

A **sink** is the place where the tracer writes:

| Sink | Where the events go |
| --- | --- |
| `SlogSink{Logger: logger}` | into your normal log with `log/slog`. Use a JSON handler: `slog.New(slog.NewJSONHandler(os.Stdout, nil))`. |
| `NewJSONLines(w)` | one line of JSON for each event, to a file or the screen |
| `&Memory{}` | into memory, for a test. `Lines()` returns them as a log. |
| `SinkFunc(f)` | to a function of your own. It gets the event without the name `qedo`, so write `{"qedo": …}` around it. |

For a `set` in the model, use `qedo.SetOf(1, 2)`. Maps, slices and structs become JSON as usual.

## Finding a race

A **race** is a mistake that shows only when the timing is bad. `Explore` runs the calls in every order in which they can get in each
other's way, and compares each run with the model:

```go title="race_test.go"
package jar

import (
	"sync"
	"testing"

	qedo "github.com/huyz0/qedo/libs/go"
)

type SharedJar struct {
	lock           sync.Mutex
	cookies, eaten int
	diary          *qedo.Tracer
}

func (j *SharedJar) Take(kid int) bool {
	j.diary.Checkpoint(kid) // Somebody else may come in here.
	j.lock.Lock()
	defer j.lock.Unlock()
	seen := j.cookies
	if seen == 0 {
		return false
	}
	j.cookies = seen - 1
	j.eaten++
	j.diary.Step("take").Actor("Kid", kid).Set("cookies", j.cookies).Set("eaten", j.eaten).Emit()
	return true
}

func TestTwoKidsAtOnce(t *testing.T) {
	qedo.Explore(t, "cookie-jar.qed", func(diary *qedo.Tracer) qedo.System {
		jar := &SharedJar{cookies: 3, diary: diary}
		return qedo.System{
			Calls: []qedo.Call{
				qedo.OneStep("Kid 1", func() bool { return jar.Take(1) }),
				qedo.OneStep("Kid 2", func() bool { return jar.Take(2) }),
			},
			State: func() map[string]any {
				return map[string]any{"cookies": jar.cookies, "eaten": jar.eaten}
			},
		}
	}, qedo.ExploreOptions{})
}
```

The checkpoint is a line in your own code, here in `Take`. It marks a place where another goroutine may come in. The rest is the test. These are its parts:

| Part | What it is |
| --- | --- |
| `"cookie-jar.qed"` | the model |
| the function | makes a new jar for each order, with the tracer that it gets |
| `Calls` | the calls that happen at the same time. The model needs a copy of the actor for each. |
| `OneStep` | a call that takes one step if it returns true, and none if it returns false. For several steps, write `qedo.Call{Name: "Kid 1", Run: …}`, where `Run` returns how many it took. |
| `State` | returns every variable of the model. If you leave one out, a mistake in it can stay hidden. |

Rules for the checkpoints:

- **Between two checkpoints, a call runs alone.** So a race shows only if a checkpoint stands where it happens. If you delete the lock in this example, the test still passes: there is no checkpoint between reading and writing `cookies`.
- Put one between reading a value and writing it, before taking a lock, and around something slow.
- Never put one inside of a lock.
- The number in it is only for you. With another tracer, a checkpoint does nothing.

Rules for the code:

- It must do the same each time. So it cannot depend on the clock, on random numbers, or on anything that is left over from the order before, such as a package variable.
- A call cannot wait for another call, such as for a message on a channel. Only one runs at a time, so it would wait for ever.
- Goroutines that a call starts must end before the call does, and must not come to a checkpoint.

### When it fails

A failure shows one order, such as `1,2,2,1`, and the steps up to the mistake. To run only this order again, write `qedo.ExploreOptions{Only: "1,2,2,1"}` as the last argument.
Remove that when the race is gone.

The test also fails if it could not be sure: a call took a step without an event, a checkpoint stood inside of a lock,
no call came to a checkpoint, or there were more than 1000 orders. It does not find a call that got a no although the model allows
it. For that, use [generated tests](#running-generated-tests).

These are all options:

| Option | What it does |
| --- | --- |
| `Only: "1,2,2,1"` | runs one order |
| `Max: 5000` | allows more orders than 1000 |
| `Sample: 200` | tries 200 random orders instead of all, for tests with very many |
| `Seed: 7` | chooses other random orders |
| `Timeout: time.Minute` | how long a call may take between two checkpoints. Without it, 10 seconds. |
| `Model: "Jar"` | chooses a model, if the file has several |

`go test -v` shows how many orders ran, and which calls got a no.

**Watch out:** Go does not run a test again if it sees no change, and prints `(cached)`. After a new version of `qedo`, or a change to a model
outside of the Go module or to one that your model imports, run `go test -count=1`.

`Explore` runs one call at a time. So it cannot find two goroutines that touch the same memory at the very same moment, such as
two that write a map without a lock. For that, let the calls really run at the same time in a normal test, with `go test -race`.

## Running generated tests

Qedo writes the tests into a file:

```sh
qedo tests --negative cookie-jar.qed -o tests.json
```

An **adapter** tells them how to use your code. [`qedo bind`](https://huyz0.github.io/qedo/docs/connect/bind/) can write it for you. This one is written by hand, in `own_adapter_test.go`:

```go title="own_adapter_test.go"
package jar

import (
	"fmt"
	"testing"

	qedo "github.com/huyz0/qedo/libs/go"
)

type ownAdapter struct{ jar *Jar }

// Reset fills the jar as the first step of the test says.
func (a ownAdapter) Reset(first qedo.Step) {
	a.jar.cookies = int(first.State["cookies"].(float64))
	a.jar.eaten = int(first.State["eaten"].(float64))
}

// Run lets a kid take a cookie, and compares the answer with the one that the test wants.
func (a ownAdapter) Run(step qedo.Step) error {
	if step.Step != "take" {
		return fmt.Errorf("the jar has no step %s", step.Step)
	}
	got := a.jar.Take(step.IntID())
	if want := !step.Refuse; got != want {
		return fmt.Errorf("the jar said %v, the model says %v", got, want)
	}
	return nil
}

// Observe looks into the jar.
func (a ownAdapter) Observe() map[string]any {
	return map[string]any{"cookies": a.jar.cookies, "eaten": a.jar.eaten}
}

func TestOwnAdapter(t *testing.T) {
	file, err := qedo.LoadTests("tests.json")
	if err != nil {
		t.Fatal(err)
	}
	newJar := func() qedo.Adapter { return ownAdapter{&Jar{}} }
	qedo.ForEach(t, file, newJar, qedo.Options{})
}
```

| Part | What it does |
| --- | --- |
| `Reset` | puts your code into the state in which the test starts |
| `Run` | lets your code take one step. It returns an error if your code did not give the answer that the test wants. |
| `Observe` | returns the values, with their names in the model. Values that you leave out are not compared. |
| `LoadTests`, `ForEach` | read the file, and run each test as a subtest |

What a test gives to `run` is a step:

| Part of the step | What it holds |
| --- | --- |
| `step.Step` | the name of the action, here `take` |
| `step.Actor` | the name of the actor, here `Kid` |
| `step.IntID()` | the number of the copy: 1 or 2. For `actor Kid in Names` it is 0. Use `step.ID` there, which holds the name. |
| `step.Arg("n")` | what stands in the parentheses of the action. A `take(n: 1..2)` has an `n`. |
| `step.State` | all values that the model has after this step |
| `step.Refuse` | true if your code must say no here. These steps come from `--negative`. |
| `step.Open` | true if the model allows several results here. Make your code take the one in the test. |
| `step.Who()` | who it is, as the model writes it: `Kid[1]` |

Each test gets a new adapter, so that it starts with a new jar. If you want a report and no subtests, use `qedo.Run`.

Numbers in `State` and from `Arg` are `float64`, as always with JSON in Go.

If a step is `Open` and your code takes another result, its test fails with `the model allows other outcomes here`, although the code may be right. For such code, [log the steps](#logging-steps) and let `qedo verify` compare.

`Record` in `qedo.Options` also writes the values of your code in each test into a log. A wrong yes or no is not in that log, only in the result of the test.

If a test fails, it names the step and the difference:

```text
step 1 (Kid[1] take): expected cookies = 2, the code has 3
```

### Everything in one command

This writes the tests and the adapter, and then runs them. [One command from model to result](https://huyz0.github.io/qedo/docs/real-code/#one-command-from-model-to-result) explains it.
You also need [one small test](https://huyz0.github.io/qedo/docs/connect/generate-tests/#run-them) that uses the new adapter.

```sh
qedo tests --negative cookie-jar.qed -o tests.json --bind binding_test.go -- go test .
```

## Examples

- [`examples/jar`](examples/jar) is a complete example of such a command.
- [`examples/cookie-jar/go`](../../examples/cookie-jar/go) has the code on this page.
- [`examples/bank`](examples/bank) checks a bank that is right, one with a race that a log shows, and one with a wrong comparison that the generated tests find.
