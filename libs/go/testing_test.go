package qedo

import (
	"encoding/json"
	"errors"
	"os"
	"path/filepath"
	"reflect"
	"strings"
	"testing"
)

const counterTests = `{"qedo_tests":1,"model":"Counter","types":{"n":"int","s":{"set":"int"}},"tests":[
 {"name":"up","steps":[{"init":true,"state":{"n":0,"s":[]}},{"step":"Up","state":{"n":1,"s":[1]}}]},
 {"name":"twice","steps":[{"init":true,"state":{"n":0,"s":[]}},{"step":"Up","actor":"C","id":1,"state":{"n":1,"s":[1]}},{"step":"Up","actor":"C","id":2,"state":{"n":2,"s":[2,1]}}]}]}`

type counter struct {
	n, by int
	s     Set[int]
}

func (c *counter) Reset(init Step) {
	c.n = int(init.State["n"].(float64))
	c.s = SetOf[int]()
}

func (c *counter) Run(step Step) error {
	if step.Step != "Up" {
		return errors.New("unknown step")
	}
	c.n += c.by
	c.s[c.n] = struct{}{}
	return nil
}

func (c *counter) Observe() map[string]any { return map[string]any{"n": c.n, "s": c.s} }

func file(t *testing.T, text string) *TestFile {
	t.Helper()
	f, err := ParseTests([]byte(text))
	if err != nil {
		t.Fatal(err)
	}
	return f
}

func TestParse(t *testing.T) {
	f := file(t, counterTests)
	if f.Model != "Counter" || len(f.Tests) != 2 || f.Tests[1].Steps[1].Who() != "C[1]" || f.Tests[1].Steps[1].IntID() != 1 {
		t.Fatalf("%+v", f)
	}
	bare := file(t, `{"qedo_tests":1,"tests":[{"steps":[{"init":true,"open":true,"state":3}]}]}`)
	want := &TestFile{Tests: []TestCase{{Name: "test", Steps: []Step{{Init: true, Open: true, State: map[string]any{}}}}}}
	if !reflect.DeepEqual(bare, want) {
		t.Fatalf("%+v", bare)
	}
	for text, msg := range map[string]string{
		"x":                              "not a test file: ",
		"{}":                             "`qedo_tests` must be 1",
		`{"qedo_tests":1}`:              "no `tests`",
		`{"qedo_tests":1,"tests":[{}]}`: "a test needs `steps`",
		`{"qedo_tests":1,"tests":[{"steps":[]}]}`:             "must start with its initial state",
		`{"qedo_tests":1,"tests":[{"steps":[{"step":"a"}]}]}`: "must start with its initial state",
	} {
		if _, err := ParseTests([]byte(text)); err == nil || !strings.Contains(err.Error(), msg) {
			t.Errorf("%s: %v", text, err)
		}
	}
	empty := file(t, `{"qedo_tests":1,"tests":[]}`)
	if len(empty.Tests) != 0 || empty.Tests == nil {
		t.Fatal("no tests")
	}
}

func TestArguments(t *testing.T) {
	f := file(t, `{"qedo_tests":1,"tests":[{"steps":[{"init":true},{"step":"take","actor":"C","id":1,"args":{"who":"ana","n":2}},{"step":"put","args":{}}]}]}`)
	take, put := f.Tests[0].Steps[1], f.Tests[0].Steps[2]
	if take.Arg("n") != 2.0 || take.Arg("who") != "ana" {
		t.Fatalf("%+v", take)
	}
	if got := take.describe(); got != "C[1] take(n: 2, who: ana)" {
		t.Error(got)
	}
	if got := put.describe(); got != "put" {
		t.Error(got)
	}
	defer func() {
		if got := recover(); got != "the test has no argument `n`; write the tests again with `qedo tests`" {
			t.Error(got)
		}
	}()
	put.Arg("n")
}

func TestLoad(t *testing.T) {
	p := filepath.Join(t.TempDir(), "t.json")
	if err := os.WriteFile(p, []byte(counterTests), 0o600); err != nil {
		t.Fatal(err)
	}
	if f, err := LoadTests(p); err != nil || len(f.Tests) != 2 {
		t.Fatal(f, err)
	}
	if _, err := LoadTests(filepath.Join(t.TempDir(), "none.json")); err == nil {
		t.Fatal("a missing file is an error")
	}
}

func TestRun(t *testing.T) {
	f := file(t, counterTests)
	r := Run(f, func() Adapter { return &counter{by: 1} }, Options{})
	if !r.Passed() || r.Summary() != "2 of 2 tests passed\n" {
		t.Fatal(r.Summary())
	}
	r = Run(f, func() Adapter { return &counter{by: 2} }, Options{})
	want := "0 of 2 tests passed\n  ✗ up: step 1 (Up): expected n = 1, the code has 2\n  ✗ twice: step 1 (C[1] Up): expected n = 1, the code has 2\n"
	if r.Passed() || r.Summary() != want {
		t.Fatal(r.Summary())
	}
	ForEach(t, f, func() Adapter { return &counter{by: 1} }, Options{})
}

type fake struct {
	err  error
	seen map[string]any
}

func (f fake) Reset(Step)              {}
func (f fake) Run(Step) error          { return f.err }
func (f fake) Observe() map[string]any { return f.seen }

func TestFailures(t *testing.T) {
	f := file(t, counterTests)
	first := func(a Adapter, file *TestFile) string {
		return Run(file, func() Adapter { return a }, Options{}).Results[0].Failure
	}
	if got := first(fake{err: errors.New("no")}, f); got != "step 1 (Up): the code refused it: no" {
		t.Error(got)
	}
	if got := first(fake{seen: map[string]any{"m": 1}}, f); got != "initial state: the code reports `m`, which the model does not have" {
		t.Error(got)
	}
	open := file(t, `{"qedo_tests":1,"tests":[{"name":"t","steps":[{"init":true,"state":{"b":false}},{"step":"Pick","open":true,"state":{"b":true}}]}]}`)
	if got := first(fake{seen: map[string]any{"b": false}}, open); got != "step 1 (Pick): expected b = true, the code has false (the model allows other outcomes here; make the code take this one)" {
		t.Error(got)
	}
	shut := file(t, `{"qedo_tests":1,"tests":[{"name":"t","steps":[{"init":true,"state":{"b":false}},{"step":"Pick","state":{"b":true}}]}]}`)
	if got := first(fake{seen: map[string]any{"b": false}}, shut); got != "step 1 (Pick): expected b = true, the code has false" {
		t.Error(got)
	}
}

func TestRecord(t *testing.T) {
	f := file(t, counterTests)
	log := &Memory{}
	Run(f, func() Adapter { return &counter{by: 1} }, Options{Record: func(name string) *Tracer { return NewTracer(log).WithRun(name) }})
	lines := strings.Split(strings.TrimSpace(log.Lines()), "\n")
	want := []string{
		`{"qedo":{"init":true,"state":{"n":0,"s":[]},"run":"up","seq":0}}`,
		`{"qedo":{"step":"Up","state":{"n":1,"s":[1]},"run":"up","seq":1}}`,
		`{"qedo":{"init":true,"state":{"n":0,"s":[]},"run":"twice","seq":0}}`,
		`{"qedo":{"step":"Up","actor":"C","id":1,"state":{"n":1,"s":[1]},"run":"twice","seq":1}}`,
		`{"qedo":{"step":"Up","actor":"C","id":2,"state":{"n":2,"s":[1,2]},"run":"twice","seq":2}}`,
	}
	if !reflect.DeepEqual(lines, want) {
		t.Fatalf("%q", lines)
	}
	single := file(t, `{"qedo_tests":1,"tests":[{"name":"t","steps":[{"init":true,"state":{}},{"step":"go","actor":"Server","state":{}}]}]}`)
	log2 := &Memory{}
	Run(single, func() Adapter { return fake{} }, Options{Record: func(string) *Tracer { return NewTracer(log2) }})
	if !strings.Contains(log2.Lines(), `{"step":"go","actor":"Server","seq":1}`) {
		t.Fatal(log2.Lines())
	}
}

func TestWho(t *testing.T) {
	for _, c := range []struct {
		s    Step
		want string
	}{
		{Step{Step: "go"}, ""},
		{Step{Actor: "A"}, "A"},
		{Step{Actor: "A", ID: 2.0}, "A[2]"},
		{Step{Actor: "A", ID: "x"}, "A[x]"},
	} {
		if got := c.s.Who(); got != c.want {
			t.Errorf("%+v: %q", c.s, got)
		}
	}
	if (Step{Step: "go"}).describe() != "go" || (Step{Step: "go", Actor: "A"}).describe() != "A go" {
		t.Error("describe")
	}
	if (Step{ID: "x"}).IntID() != 0 {
		t.Error("IntID of a key")
	}
}

func j(t *testing.T, s string) any {
	t.Helper()
	var v any
	if err := json.Unmarshal([]byte(s), &v); err != nil {
		t.Fatal(err)
	}
	return v
}

func TestSame(t *testing.T) {
	cases := []struct {
		typ, a, b string
		want      bool
	}{
		{`{"set":"int"}`, `[1,2]`, `[2,1]`, true},
		{`{"set":"int"}`, `[1,2]`, `[2,3]`, false},
		{`{"set":"int"}`, `[1,2]`, `[1]`, false},
		{`{"set":"int"}`, `[1]`, `[1,2]`, false},
		{`{"set":"int"}`, `[1]`, `[1,1]`, false},
		{`{"set":"int"}`, `[1,2]`, `[1,1]`, false},
		{`{"set":"int"}`, `[1,1]`, `[1,2]`, false},
		{`{"set":"int"}`, `[1]`, `{"a":1}`, false},
		{`{"set":"int"}`, `{"a":1}`, `[1]`, false},
		{`{"set":"int"}`, `[]`, `{"a":1}`, false},
		{`{"map":["int"]}`, `{"1":2}`, `{"1":2}`, true},
		{`{"optional":"int"}`, `null`, `1`, false},
		{`{"optional":{"list":"int"}}`, `null`, `[]`, false},
		{`{"optional":{"record":{}}}`, `{}`, `null`, false},
		{`{"set":{"set":"int"}}`, `[[1,2],[3]]`, `[[3],[2,1]]`, true},
		{`null`, `1`, `1`, true},
		{`null`, `[1,2]`, `[2,1]`, false},
		{`null`, `[1]`, `[1,2]`, false},
		{`null`, `[1]`, `{"a":1}`, false},
		{`{"list":{"set":"int"}}`, `[[1,2]]`, `[[2,1]]`, true},
		{`{"tuple":["int",{"set":"int"}]}`, `[1,[1,2]]`, `[1,[2,1]]`, true},
		{`{"tuple":["int",{"set":"int"}]}`, `[1,[1,2]]`, `[2,[2,1]]`, false},
		{`{"map":["int",{"set":"int"}]}`, `{"1":[1,2]}`, `{"1":[2,1]}`, true},
		{`{"map":["int",{"set":"int"}]}`, `{"1":[1,2]}`, `{"2":[2,1]}`, false},
		{`{"map":["int",{"set":"int"}]}`, `{"1":[1]}`, `{"1":[1],"2":[]}`, false},
		{`{"map":["int",{"set":"int"}]}`, `{"1":[1]}`, `[[1,[1]]]`, false},
		{`{"optional":{"set":"int"}}`, `null`, `null`, true},
		{`{"optional":{"set":"int"}}`, `[1,2]`, `[2,1]`, true},
		{`{"optional":{"set":"int"}}`, `null`, `[]`, false},
		{`{"optional":{"set":"int"}}`, `[]`, `null`, false},
		{`{"record":{"s":{"set":"int"},"n":"int"}}`, `{"s":[1,2],"n":1}`, `{"n":1,"s":[2,1]}`, true},
		{`{"record":{"s":{"set":"int"},"n":"int"}}`, `{"s":[1,2],"n":1}`, `{"n":1}`, false},
		{`{"record":{"s":{"set":"int"},"n":"int"}}`, `{"s":[1,2],"n":1}`, `{"n":1,"t":[1,2]}`, false},
		{`{"record":{"n":"int"}}`, `{"n":1}`, `[1]`, false},
		{`"int"`, `{"a":1}`, `{"a":1}`, true},
		{`{"variant":{"Put":{"s":{"set":"int"}},"Empty":{}}}`, `{"Put":{"s":[1,2]}}`, `{"Put":{"s":[2,1]}}`, true},
		{`{"variant":{"Put":{"s":{"set":"int"}},"Empty":{}}}`, `{"Put":{"s":[1,2]}}`, `{"Put":{"s":[3]}}`, false},
		{`{"variant":{"Put":{"s":{"set":"int"}},"Empty":{}}}`, `{"Put":{"s":[]}}`, `{"Get":{"s":[]}}`, false},
		{`{"variant":{"Put":{"s":{"set":"int"}},"Empty":{}}}`, `{"Put":{"s":[]}}`, `{"Put":{"s":[]},"Get":{}}`, false},
		{`{"variant":{"Put":{"s":{"set":"int"}},"Empty":{}}}`, `{"Put":{"s":[]},"Get":{}}`, `{"Put":{"s":[]}}`, false},
		{`{"variant":{"Put":{"s":{"set":"int"}},"Empty":{}}}`, `"Empty"`, `"Empty"`, true},
		{`{"variant":{"Put":{"s":{"set":"int"}},"Empty":{}}}`, `"Empty"`, `{"Put":{"s":[]}}`, false},
	}
	for _, c := range cases {
		if got := Same(j(t, c.typ), j(t, c.a), j(t, c.b)); got != c.want {
			t.Errorf("Same(%s, %s, %s) = %v", c.typ, c.a, c.b, got)
		}
	}
}

func TestPassedTestsAreNoted(t *testing.T) {
	file, err := ParseTests([]byte(`{"qedo_tests":1,"id":"ab12","types":{"n":"int"},"tests":[
		{"name":"test 1","steps":[{"init":true,"state":{"n":0}}]},
		{"name":"test 2","steps":[{"init":true,"state":{"n":1}}]}]}`))
	if err != nil || file.ID != "ab12" {
		t.Fatal(file, err)
	}
	path := filepath.Join(t.TempDir(), "receipt")
	t.Setenv("QEDO_RECEIPT", path)
	run := func(want ...bool) {
		t.Helper()
		for i, test := range file.Tests {
			if got := RunTest(file, test, fake{seen: map[string]any{"n": 0}}, Options{}) == ""; got != want[i] {
				t.Errorf("%s passed: %v", test.Name, got)
			}
		}
	}
	// Qedo makes the file, so nobody else does.
	run(true, false)
	if _, err := os.Stat(path); !os.IsNotExist(err) {
		t.Error("the file was made", err)
	}
	if err := os.WriteFile(path, nil, 0o600); err != nil {
		t.Fatal(err)
	}
	run(true, false)
	run(true, false)
	if got, _ := os.ReadFile(path); string(got) != "ab12\ttest 1\nab12\ttest 1\n" {
		t.Errorf("%q", got)
	}
}

func TestParseRefusesNumbersThatAreNotExact(t *testing.T) {
	file := func(step string) string {
		return `{"qedo_tests":1,"tests":[{"steps":[{"init":true},` + step + `]}]}`
	}
	for _, step := range []string{
		`{"step":"a","id":9007199254740992}`,
		`{"step":"a","args":{"n":-9007199254740993}}`,
		`{"step":"a","state":{"a":1,"b":[{"c":2},{"c":9007199254740993}]}}`,
	} {
		_, err := ParseTests([]byte(file(step)))
		if err == nil || !strings.Contains(err.Error(), "up to 2^53 - 1") {
			t.Errorf("%s: %v", step, err)
		}
	}
	ok := `{"step":"a","id":9007199254740991,"args":{"n":-9007199254740991},"state":{"a":["x",true,null]}}`
	if _, err := ParseTests([]byte(file(ok))); err != nil {
		t.Error(err)
	}
}
