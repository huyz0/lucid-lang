package qedo

import (
	"encoding/json"
	"errors"
	"fmt"
	"math"
	"os"
	"sort"
	"strings"
	"testing"
)

// A TestFile is a file written by `qedo tests`.
type TestFile struct {
	Model string
	// ID tells the tests of this file from others, "" if the file has none.
	ID string
	// Each variable's type, as `qedo tests` describes it.
	Types map[string]any
	Tests []TestCase
}

// A TestCase is the initial state followed by the steps to take.
type TestCase struct {
	Name  string
	Steps []Step
}

// A Step of a test, in the same form as a logged step event.
type Step struct {
	Init  bool
	Step  string
	Actor string
	// ID is the copy's number or key, nil for a single actor.
	ID any
	// Args are the arguments of an action with parameters, by name.
	Args map[string]any
	// State is the whole state after the step, by variable name.
	State map[string]any
	// Open means the model allows other outcomes; the adapter should make
	// the code take this one.
	Open bool
	// Refuse requires the action to return false without changing state.
	Refuse bool
}

// Who is the acting copy as the model writes it: "Teller[1]", "Server", or
// "" for a top-level action.
func (s Step) Who() string {
	switch id := s.ID.(type) {
	case nil:
		return s.Actor
	case string:
		return fmt.Sprintf("%s[%s]", s.Actor, id)
	default:
		return fmt.Sprintf("%s[%s]", s.Actor, marshal(id))
	}
}

// IntID is the copy's number for `count N` actors (0 if there is none).
func (s Step) IntID() int {
	f, _ := s.ID.(float64)
	return int(f)
}

// Arg is the argument for a parameter. It panics if there is none, as in a
// test file written before the model had the parameter.
func (s Step) Arg(name string) any {
	v, ok := s.Args[name]
	if !ok {
		panic(fmt.Sprintf("the test has no argument `%s`; write the tests again with `qedo tests`", name))
	}
	return v
}

func (s Step) describe() string {
	name := s.Step
	if len(s.Args) > 0 {
		args := make([]string, 0, len(s.Args))
		for k, v := range s.Args {
			text, ok := v.(string)
			if !ok {
				text = string(marshal(v))
			}
			args = append(args, k+": "+text)
		}
		sort.Strings(args)
		name += "(" + strings.Join(args, ", ") + ")"
	}
	if w := s.Who(); w != "" {
		return w + " " + name
	}
	return name
}

type fileJSON struct {
	QedoTests int            `json:"qedo_tests"`
	Model     string         `json:"model"`
	ID        string         `json:"id"`
	Types     map[string]any `json:"types"`
	Tests     *[]struct {
		Name  string            `json:"name"`
		Steps *[]map[string]any `json:"steps"`
	} `json:"tests"`
}

// ParseTests reads a file written by `qedo tests`.
func ParseTests(data []byte) (*TestFile, error) {
	var f fileJSON
	if err := json.Unmarshal(data, &f); err != nil {
		return nil, fmt.Errorf("not a test file: %w", err)
	}
	if f.QedoTests != 1 {
		return nil, errors.New("not a test file: `qedo_tests` must be 1")
	}
	if f.Tests == nil {
		return nil, errors.New("not a test file: no `tests`")
	}
	out := &TestFile{Model: f.Model, ID: f.ID, Types: f.Types, Tests: []TestCase{}}
	for _, t := range *f.Tests {
		if t.Steps == nil {
			return nil, errors.New("a test needs `steps`")
		}
		tc := TestCase{Name: t.Name}
		if tc.Name == "" {
			tc.Name = "test"
		}
		for _, s := range *t.Steps {
			step := Step{State: map[string]any{}}
			step.Init, _ = s["init"].(bool)
			step.Step, _ = s["step"].(string)
			step.Actor, _ = s["actor"].(string)
			step.ID = s["id"]
			step.Args, _ = s["args"].(map[string]any)
			step.Refuse, _ = s["refuse"].(bool)
			step.Open, _ = s["open"].(bool)
			if st, ok := s["state"].(map[string]any); ok {
				step.State = st
			}
			for _, v := range []any{s["id"], s["args"], s["state"]} {
				if n, ok := tooLarge(v); ok {
					return nil, fmt.Errorf("a test has a number of about %.0f, but Go tests hold whole numbers only "+
						"up to 2^53 - 1. Use smaller numbers in the model", n)
				}
			}
			tc.Steps = append(tc.Steps, step)
		}
		if len(tc.Steps) == 0 || !tc.Steps[0].Init {
			return nil, errors.New("a test must start with its initial state")
		}
		out.Tests = append(out.Tests, tc)
	}
	return out, nil
}

// tooLarge finds a number of a decoded JSON value that a float64 may have
// rounded.
func tooLarge(v any) (float64, bool) {
	switch v := v.(type) {
	case float64:
		return v, math.Abs(v) >= 1<<53
	case []any:
		for _, x := range v {
			if n, ok := tooLarge(x); ok {
				return n, true
			}
		}
	case map[string]any:
		for _, x := range v {
			if n, ok := tooLarge(x); ok {
				return n, true
			}
		}
	}
	return 0, false
}

// LoadTests reads a test file from disk.
func LoadTests(path string) (*TestFile, error) {
	data, err := os.ReadFile(path)
	if err != nil {
		return nil, err
	}
	return ParseTests(data)
}

// An Adapter connects tests to the code under test.
type Adapter interface {
	// Reset puts the code in the test's initial state (init.State).
	Reset(init Step)
	// Run makes the code take a step. An error means the code refused it.
	Run(step Step) error
	// Observe reports the variables the code can, by model name. Variables
	// left out are not compared.
	Observe() map[string]any
}

// A TestResult is the outcome of one test.
type TestResult struct {
	Name string
	// Failure is the first difference, or "".
	Failure string
}

// A Report holds the results of a whole file.
type Report struct {
	Results []TestResult
}

// Passed reports whether every test passed.
func (r Report) Passed() bool {
	for _, t := range r.Results {
		if t.Failure != "" {
			return false
		}
	}
	return true
}

// Summary is "3 of 4 tests passed" and each failure on its own line.
func (r Report) Summary() string {
	var b strings.Builder
	ok := 0
	for _, t := range r.Results {
		if t.Failure == "" {
			ok++
		}
	}
	fmt.Fprintf(&b, "%d of %d tests passed\n", ok, len(r.Results))
	for _, t := range r.Results {
		if t.Failure != "" {
			fmt.Fprintf(&b, "  ✗ %s: %s\n", t.Name, t.Failure)
		}
	}
	return b.String()
}

// Options change how tests run.
type Options struct {
	// Record, if set, gives a tracer per test; each observed state is written
	// as a step event so `qedo verify` can check runs whose steps were open.
	Record func(test string) *Tracer
}

// Run runs every test with a fresh adapter.
func Run(file *TestFile, newAdapter func() Adapter, opts Options) Report {
	var r Report
	for _, t := range file.Tests {
		r.Results = append(r.Results, TestResult{Name: t.Name, Failure: RunTest(file, t, newAdapter(), opts)})
	}
	return r
}

// ForEach runs each test as a subtest of t.
func ForEach(t *testing.T, file *TestFile, newAdapter func() Adapter, opts Options) {
	for _, tc := range file.Tests {
		t.Run(tc.Name, func(t *testing.T) {
			if f := RunTest(file, tc, newAdapter(), opts); f != "" {
				t.Error(f)
			}
		})
	}
}

func emit(tr *Tracer, step Step, seen map[string]any) {
	if tr == nil || step.Refuse {
		return
	}
	e := tr.Init()
	if !step.Init {
		e = tr.Step(step.Step)
	}
	if step.Actor != "" {
		if step.ID == nil {
			e.Single(step.Actor)
		} else {
			e.Actor(step.Actor, step.ID)
		}
	}
	for k, v := range seen {
		e.Set(k, v)
	}
	e.Emit()
}

// RunTest runs one test and returns its first difference, or "".
func RunTest(file *TestFile, t TestCase, a Adapter, opts Options) string {
	failure := runTest(file, t, a, opts)
	if failure == "" {
		notePassed(file, t.Name)
	}
	return failure
}

// notePassed tells `qedo tests … -- COMMAND` that a test passed, through the
// file that it names. Without the note, Qedo reports the test as not run, so
// errors need no word.
func notePassed(file *TestFile, test string) {
	out, err := os.OpenFile(os.Getenv("QEDO_RECEIPT"), os.O_APPEND|os.O_WRONLY, 0)
	if err != nil {
		return
	}
	defer out.Close()
	_, _ = out.WriteString(file.ID + "\t" + test + "\n")
}

func runTest(file *TestFile, t TestCase, a Adapter, opts Options) string {
	var tr *Tracer
	if opts.Record != nil {
		tr = opts.Record(t.Name)
	}
	init := t.Steps[0]
	a.Reset(init)
	seen := a.Observe()
	emit(tr, init, seen)
	if d := compare(file.Types, init, seen); d != "" {
		return "initial state: " + d
	}
	for i, step := range t.Steps[1:] {
		what := fmt.Sprintf("step %d (%s)", i+1, step.describe())
		if err := a.Run(step); err != nil {
			if step.Refuse {
				return fmt.Sprintf("%s: refusal check failed: %v", what, err)
			}
			return fmt.Sprintf("%s: the code refused it: %v", what, err)
		}
		seen = a.Observe()
		emit(tr, step, seen)
		if d := compare(file.Types, step, seen); d != "" {
			if step.Open {
				d += " (the model allows other outcomes here; make the code take this one)"
			}
			return what + ": " + d
		}
	}
	return ""
}

// normalize turns a Go value into decoded JSON (numbers as float64).
func normalize(v any) any {
	var out any
	_ = json.Unmarshal(marshal(v), &out)
	return out
}

func compare(types map[string]any, step Step, seen map[string]any) string {
	keys := make([]string, 0, len(seen))
	for k := range seen {
		keys = append(keys, k)
	}
	sort.Strings(keys)
	for _, k := range keys {
		want, ok := step.State[k]
		if !ok {
			return fmt.Sprintf("the code reports `%s`, which the model does not have", k)
		}
		got := normalize(seen[k])
		if !Same(types[k], want, got) {
			return fmt.Sprintf("expected %s = %s, the code has %s", k, marshal(want), marshal(got))
		}
	}
	return ""
}

// Same reports whether two decoded JSON values are equal as values of a
// type from a test file: sets in any order but with each value once, numbers by
// value.
func Same(typ, a, b any) bool {
	t, _ := typ.(map[string]any)
	if elem, ok := t["set"]; ok {
		xs, ok1 := a.([]any)
		ys, ok2 := b.([]any)
		if !ok1 || !ok2 {
			return false
		}
		// The model has each value once, so code that has one twice is wrong.
		return len(xs) == len(ys) && within(elem, xs, ys) && within(elem, ys, xs)
	}
	if kv, ok := t["map"].([]any); ok && len(kv) == 2 {
		if xs, ok := a.(map[string]any); ok {
			ys, ok := b.(map[string]any)
			return ok && sameFields(xs, ys, func(string) any { return kv[1] })
		}
	}
	if vt, ok := t["variant"].(map[string]any); ok {
		xs, ok1 := a.(map[string]any)
		ys, ok2 := b.(map[string]any)
		if ok1 && ok2 {
			if len(xs) != 1 || len(ys) != 1 {
				return false
			}
			for name, x := range xs {
				y, ok := ys[name]
				return ok && Same(map[string]any{"record": vt[name]}, x, y)
			}
		}
		return a == b
	}
	if inner, ok := t["optional"]; ok {
		if a == nil && b == nil {
			return true
		}
		return Same(inner, a, b)
	}
	switch x := a.(type) {
	case []any:
		y, ok := b.([]any)
		if !ok || len(x) != len(y) {
			return false
		}
		tuple, _ := t["tuple"].([]any)
		for i := range x {
			elem := t["list"]
			if i < len(tuple) {
				elem = tuple[i]
			}
			if !Same(elem, x[i], y[i]) {
				return false
			}
		}
		return true
	case map[string]any:
		y, ok := b.(map[string]any)
		fields, _ := t["record"].(map[string]any)
		return ok && sameFields(x, y, func(k string) any { return fields[k] })
	}
	return a == b
}

func within(elem any, xs, ys []any) bool {
	for _, x := range xs {
		found := false
		for _, y := range ys {
			if Same(elem, x, y) {
				found = true
				break
			}
		}
		if !found {
			return false
		}
	}
	return true
}

func sameFields(xs, ys map[string]any, typeOf func(string) any) bool {
	if len(xs) != len(ys) {
		return false
	}
	for k, x := range xs {
		y, ok := ys[k]
		if !ok || !Same(typeOf(k), x, y) {
			return false
		}
	}
	return true
}
