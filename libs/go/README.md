# Qedo for Go

`github.com/huyz0/qedo/libs/go` checks real Go code against a Qedo model (§8.5 of the spec):

- **Trace checking.** Log a step event wherever the code takes a step the model has, then run `qedo verify model.qed app.log`.
- **Generated tests.** `qedo tests model.qed -o tests.json` writes test cases; `qedo.ForEach` runs each as a Go subtest through your `Adapter`.

## Logging steps

```go
logger := slog.New(slog.NewJSONHandler(os.Stdout, nil))
tracer := qedo.NewTracer(qedo.SlogSink{Logger: logger})

tracer.Step("transfer").Actor("Teller", 1).Set("alice", alice).Set("bob", bob).Emit()
```

Emit the event after the step's last write and before releasing the lock that protects the state. Later, two events can swap: a correct run may fail, and a mistake may pass. Create one tracer per run and share it: two tracers give equal numbers, which `qedo verify` refuses.

Events go out as `slog` records with a `qedo` attribute, so they sit in your normal JSON logs. Other sinks: `NewJSONLines(w)`, `Memory` (tests), `SinkFunc`. Use `qedo.SetOf(...)` for model sets; maps, slices and structs encode as JSON.

## Finding a race

`Explore` runs calls that happen at the same time in every order, and checks each run against the model:

```go
func TestNoRace(t *testing.T) {
	qedo.Explore(t, "bank.qed", func(tr *qedo.Tracer) qedo.System {
		b := NewBank(tr) // logs its steps with tr
		return qedo.System{
			Calls: []qedo.Call{
				qedo.OneStep("Teller 1", func() bool { return b.Transfer(1) }),
				qedo.OneStep("Teller 2", func() bool { return b.Transfer(2) }),
			},
			State: func() map[string]any {
				return map[string]any{"alice": b.Alice(), "bob": b.Bob()}
			},
		}
	}, qedo.ExploreOptions{})
}
```

In the code, call `tr.Checkpoint(id)` where another goroutine may come in between, outside any lock. Between two checkpoints a call runs alone, so a race shows only if a checkpoint is where it happens. `Explore` ignores the number, so any will do. With another tracer a checkpoint does nothing.

`OneStep` is a call that takes one step of the model if it returns true, and none if it returns false. For a call that takes several, write `qedo.Call{Name: "…", Run: …}`, where `Run` returns how many it took. `State` returns every variable of the model. One that it leaves out is checked only where a step logs it.

The test fails with one order that breaks the model and the steps up to there. It also fails if it could not try the orders or trust the logs: a call that succeeded without logging its step, a checkpoint inside a lock, more than `Max` orders (1000), no checkpoint at all. It does not check whether a call that was refused should have been allowed.

The code must do the same each time: it cannot depend on clocks, random numbers or anything that outlives one order, such as a package variable.

Calls that wait for each other, such as a sender and a receiver on a channel, cannot be explored, and goroutines that the code starts itself must not reach a checkpoint. Both fail the test with a message. A call must wait for the goroutines it starts: one that goes on after the calls returned may be missed.

`Explore` runs one call at a time, so it cannot find data races, such as two goroutines that write a map without a lock. For those, also run the calls at the same time in a normal test with `go test -race`.

Remove `Only` when the race is fixed. `go test -v` shows how many orders ran and which calls were refused. Go repeats an old pass (`cached`) if it sees no change: after a new `qedo`, or a change to a model outside the Go module or to one that your model imports, run `go test -count=1`. `Explore` needs the `qedo` command on the `PATH` or in `QEDO`.

## Running generated tests

```go
type bankAdapter struct{ bank *Bank }

func (a *bankAdapter) Reset(init qedo.Step)      { /* put the code in init.State */ }
func (a *bankAdapter) Run(step qedo.Step) error  { /* take the step; an error means refused */ }
func (a *bankAdapter) Observe() map[string]any    { /* variables by model name */ }

func TestModel(t *testing.T) {
	file, err := qedo.LoadTests("tests.json")
	if err != nil {
		t.Fatal(err)
	}
	qedo.ForEach(t, file, func() qedo.Adapter { return &bankAdapter{NewBank()} }, qedo.Options{})
}
```

One command writes the cases and the adapter, then runs the tests ([how it works](../../skills/qedo/references/conformance.md#one-command-from-model-to-result)):

```sh
qedo tests --negative jar.qed -o tests.json --bind binding_test.go -- go test -count=1 .
```

`examples/jar` is that example, complete. `examples/bank` checks a correct bank, one with a lost update (trace checking finds it) and one with an off-by-one guard (the generated tests find it). Its tests need the `qedo` command in `QEDO`.
