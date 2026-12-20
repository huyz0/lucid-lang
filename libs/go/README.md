# Lucid for Go

`github.com/huyz0/lucid-lang/libs/go` checks real Go code against a Lucid model (§8.5 of the spec):

- **Trace checking.** Log a step event wherever the code takes a step the model has, then run `lucid verify model.lucid app.log`.
- **Generated tests.** `lucid tests model.lucid -o tests.json` writes test cases; `lucid.ForEach` runs each as a Go subtest through your `Adapter`.

## Logging steps

```go
logger := slog.New(slog.NewJSONHandler(os.Stdout, nil))
tracer := lucid.NewTracer(lucid.SlogSink{Logger: logger})

tracer.Step("transfer").Actor("Teller", 1).Set("alice", alice).Set("bob", bob).Emit()
```

Events go out as `slog` records with a `lucid` attribute, so they sit in your normal JSON logs. Other sinks: `NewJSONLines(w)`, `Memory` (tests), `SinkFunc`. Use `lucid.SetOf(...)` for model sets; maps, slices and structs encode as JSON.

## Running generated tests

```go
type bankAdapter struct{ bank *Bank }

func (a *bankAdapter) Reset(init lucid.Step)      { /* put the code in init.State */ }
func (a *bankAdapter) Run(step lucid.Step) error  { /* take the step; an error means refused */ }
func (a *bankAdapter) Observe() map[string]any    { /* variables by model name */ }

func TestModel(t *testing.T) {
	file, err := lucid.LoadTests("tests.json")
	if err != nil {
		t.Fatal(err)
	}
	lucid.ForEach(t, file, func() lucid.Adapter { return &bankAdapter{NewBank()} }, lucid.Options{})
}
```

`examples/bank` checks a correct bank, one with a lost update (trace checking finds it) and one with an off-by-one guard (the generated tests find it). Its tests need the `lucid` command in `LUCID`.
