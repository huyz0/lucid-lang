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
