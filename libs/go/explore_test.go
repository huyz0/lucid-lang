package qedo

import (
	"encoding/json"
	"errors"
	"fmt"
	"os"
	"path/filepath"
	"reflect"
	"runtime"
	"strings"
	"sync"
	"testing"
	"time"
)

const bankModel = "../../examples/bank.qed"

func needQedo(t *testing.T) {
	if os.Getenv("QEDO") == "" {
		t.Skip("set QEDO to the qedo command")
	}
}

// till is the bank of the model. Without safe, a transfer reads the balances,
// lets others in and writes what it read.
type till struct {
	mu         sync.Mutex
	alice, bob int
	safe       bool
	tr         *Tracer
}

func (b *till) transfer(teller int) bool {
	b.mu.Lock()
	alice, bob := b.alice, b.bob
	b.mu.Unlock()
	b.tr.Checkpoint(teller)
	b.mu.Lock()
	defer b.mu.Unlock()
	if b.safe {
		alice, bob = b.alice, b.bob
	}
	if alice < 10 {
		return false
	}
	b.alice, b.bob = alice-10, bob+10
	b.tr.Step("transfer").Actor("Teller", teller).Set("alice", b.alice).Set("bob", b.bob).Emit()
	return true
}

func bank(safe bool, alice int, tellers ...int) func(*Tracer) System {
	return func(tr *Tracer) System {
		b := &till{alice: alice, bob: 30 - alice, safe: safe, tr: tr}
		s := System{State: func() map[string]any {
			b.mu.Lock()
			defer b.mu.Unlock()
			tr.Checkpoint(1) // Does nothing outside a call.
			return map[string]any{"alice": b.alice, "bob": b.bob}
		}}
		for _, teller := range tellers {
			s.Calls = append(s.Calls, OneStep(fmt.Sprintf("Teller %d", teller), func() bool { return b.transfer(teller) }))
		}
		return s
	}
}

// check explores with the real command.
func check(model string, newSystem func(*Tracer) System, opts ExploreOptions) (string, error) {
	return explore(newSystem, opts, func(log string) (string, []string, error) { return verifyRuns(model, opts.Model, log) })
}

func TestExploreFindsTheRace(t *testing.T) {
	needQedo(t)
	_, err := check(bankModel, bank(false, 30, 1, 2), ExploreOptions{})
	if err == nil {
		t.Fatal("no race found")
	}
	for _, want := range []string{
		"explore: 4 of 6 orders fail.\nIn the order 1,2,2,1, where each number is a call that runs up to its next checkpoint or its end:\n  1 is Teller 1\n  2 is Teller 2\nBank: 1 run",
		"✗ run \"1,2,2,1\" does not conform at the log line 3: Teller[1] transfer\n",
		"then the log has Teller[1] transfer, but after this step the model has alice = 10, the log has 20",
		"set Only: \"1,2,2,1\".\nOther orders that fail: 1,2,1,2  2,1,1,2  2,1,2,1",
	} {
		if !strings.Contains(err.Error(), want) {
			t.Errorf("no %q in\n%v", want, err)
		}
	}
	if strings.HasSuffix(err.Error(), "more") {
		t.Error(err)
	}
	_, err = check(bankModel, bank(false, 30, 1, 2), ExploreOptions{Only: "2, 1,2,1"})
	if err == nil || !strings.Contains(err.Error(), "1 of 1 orders") || strings.Contains(err.Error(), "Other orders") {
		t.Error(err)
	}
	// Three calls fail in more orders than a message can hold.
	_, err = check(bankModel, bank(false, 30, 1, 2, 1), ExploreOptions{})
	if err == nil || !strings.HasSuffix(err.Error(), "  and 73 more") {
		t.Error(err)
	}
}

func TestExplorePassesTheLockedBank(t *testing.T) {
	needQedo(t)
	Explore(t, bankModel, bank(true, 30, 1, 2), ExploreOptions{})
	got, err := check(bankModel, bank(true, 30, 1, 2), ExploreOptions{Max: 6})
	if err != nil || got != "orders of 2 calls that follow the model: 6" {
		t.Error(got, err)
	}
	// Four transfers from 30: the last is refused, whoever makes it.
	got, err = check(bankModel, bank(true, 30, 1, 2, 1, 2), ExploreOptions{Max: 3000})
	if err != nil || got != "orders of 4 calls that follow the model: 2520; the code refused 2520 of 10080 calls, and whether the model allows them was not checked" {
		t.Error(got, err)
	}
	got, err = check(bankModel, bank(true, 30, 1, 2), ExploreOptions{Sample: 40, Seed: 3})
	if err != nil || got != "orders of 2 calls that follow the model: 6, from 40 random draws, not all that are possible" {
		t.Error(got, err)
	}
}

func fine(string) (string, []string, error) { return "", nil, nil }

// some is a State for code whose values do not matter.
func some() map[string]any { return map[string]any{"x": 1} }

// idle is a call that the code refuses.
var idle = OneStep("", func() bool { return false })

// A test that cannot tell anything fails.
func TestExploreNeedsSomethingToCheck(t *testing.T) {
	race := func(string) (string, []string, error) { return "report\n", []string{"1,1,2,2"}, nil }
	logs := func(tr *Tracer, n, says int) Call {
		return Call{Name: "a", Run: func() int {
			for range n {
				tr.Step("s").Emit()
			}
			tr.Checkpoint(0)
			return says
		}}
	}
	system := func(calls func(tr *Tracer) []Call) func(*Tracer) System {
		return func(tr *Tracer) System { return System{Calls: calls(tr), State: some} }
	}
	two := func(n, says int) func(*Tracer) System {
		return system(func(tr *Tracer) []Call { return []Call{logs(tr, n, says), logs(tr, n, says)} })
	}
	only := func(run func(tr *Tracer) int) func(*Tracer) System {
		return system(func(tr *Tracer) []Call { return []Call{{Run: func() int { return run(tr) }}, idle} })
	}
	round := 0
	cases := []struct {
		system func(*Tracer) System
		opts   ExploreOptions
		verify func(string) (string, []string, error)
		want   string
	}{
		{two(1, 1), ExploreOptions{Max: 5}, fine, "more than 5 orders; the first 5 follow the model"},
		{two(1, 1), ExploreOptions{Max: 5}, race, "explore: 1 of 5 orders fail.\nIn the order 1,1,2,2, where each number is a call that runs up to its next checkpoint or its end:\n  1 is a\n  2 is a\nreport\nTo run only"},
		{two(1, 1), ExploreOptions{Max: -1}, fine, "may not be negative"},
		{two(1, 1), ExploreOptions{Sample: -1}, fine, "may not be negative"},
		{two(1, 1), ExploreOptions{Timeout: -1}, fine, "may not be negative"},
		{two(1, 1), ExploreOptions{Only: "1,1,2,2", Sample: 1}, fine, "only one of Only and Sample"},
		{two(1, 1), ExploreOptions{Only: "1,x"}, fine, `"1,x" is not an order of calls`},
		{two(1, 1), ExploreOptions{Only: "0,1"}, fine, `"0,1" is not an order of calls`},
		{two(1, 1), ExploreOptions{Only: "1,1,1,2,2"}, fine, "the calls cannot run in the order 1,1,1,2,2"},
		{two(1, 1), ExploreOptions{Only: "1,1,2"}, fine, "the calls cannot run in the order 1,1,2"},
		{two(1, 1), ExploreOptions{Only: "1,1,2,2,1"}, fine, "the calls ended before the order 1,1,2,2,1 did"},
		{two(1, 1), ExploreOptions{}, func(string) (string, []string, error) { return "", nil, errors.New("no command") }, "explore: no command"},
		{two(0, 1), ExploreOptions{}, fine, "in the order 1,1, call 1 (a) took 1 step, but it logged 0"},
		{two(3, 2), ExploreOptions{}, fine, "call 1 (a) took 2 steps, but it logged 3"},
		{two(1, 0), ExploreOptions{}, fine, "call 1 (a) took 0 steps, but it logged 1"},
		{two(0, 0), ExploreOptions{}, fine, "the code refused every call in every order"},
		{only(func(tr *Tracer) int { tr.Step("s").Emit(); return 1 }), ExploreOptions{}, fine, "no call reached a checkpoint"},
		{system(func(*Tracer) []Call { return nil }), ExploreOptions{}, fine, "the system needs two Calls or more"},
		{system(func(tr *Tracer) []Call { return []Call{logs(tr, 1, 1)} }), ExploreOptions{}, fine, "the system needs two Calls or more"},
		{func(tr *Tracer) System { return System{Calls: []Call{logs(tr, 1, 1), idle}} }, ExploreOptions{}, fine, "the system has no State"},
		{func(tr *Tracer) System {
			return System{Calls: []Call{logs(tr, 1, 1), idle}, State: func() map[string]any { return nil }}
		}, ExploreOptions{}, fine, "State returned no variables"},
		{func(tr *Tracer) System {
			reads := 0
			return System{Calls: []Call{logs(tr, 1, 1), idle}, State: func() map[string]any {
				if reads++; reads > 1 {
					return nil
				}
				return some()
			}}
		}, ExploreOptions{}, fine, "State returned no variables"},
		{system(func(tr *Tracer) []Call {
			tr.Init().Emit()
			return []Call{logs(tr, 1, 1), idle}
		}), ExploreOptions{}, fine, "logged an event before its first call"},
		{func(tr *Tracer) System {
			reads := 0
			return System{Calls: []Call{logs(tr, 1, 1), idle}, State: func() map[string]any {
				if reads++; reads > 1 {
					tr.Step("late").Emit()
				}
				return some()
			}}
		}, ExploreOptions{}, fine, "in the order 1,1,2, an event was logged after the calls had returned"},
		{system(func(tr *Tracer) []Call {
			return []Call{logs(tr.WithRun("mine"), 1, 1), idle}
		}), ExploreOptions{}, fine, "an event has a `run` of its own. Log with the tracer that Explore gives"},
		{only(func(tr *Tracer) int {
			for range maxCheckpoints + 1 {
				tr.Checkpoint(1)
			}
			return 0
		}), ExploreOptions{}, fine, "explore: call 1 reached more than 100 checkpoints. If it waits for another call in a loop"},
		{system(func(tr *Tracer) []Call {
			return []Call{logs(tr, 1, 1), {Run: func() int { panic("ouch") }}}
		}), ExploreOptions{}, fine, "in the order 1,1,2, call 2 panicked: ouch\ngoroutine "},
		{only(func(*Tracer) int { runtime.Goexit(); return 1 }), ExploreOptions{}, fine, "in the order 1, call 1 ended its goroutine"},
		{system(func(tr *Tracer) []Call {
			round++
			if round > 1 {
				return []Call{idle, logs(tr, 1, 1)}
			}
			return []Call{logs(tr, 1, 1), logs(tr, 1, 1)}
		}), ExploreOptions{}, fine, "did not end or stop at the same places twice"},
	}
	for _, c := range cases {
		got, err := explore(c.system, c.opts, c.verify)
		if err == nil || !strings.HasPrefix(err.Error(), "explore: ") || !strings.Contains(err.Error(), c.want) {
			t.Errorf("want %q, got %q, %v", c.want, got, err)
		}
	}
}

func TestExploreSeesALockAroundACheckpoint(t *testing.T) {
	system := func(tr *Tracer) System {
		var mu sync.Mutex
		call := OneStep("", func() bool {
			mu.Lock()
			defer mu.Unlock()
			tr.Checkpoint(1)
			tr.Step("s").Emit()
			return true
		})
		return System{State: some, Calls: []Call{call, call}}
	}
	start := time.Now()
	_, err := explore(system, ExploreOptions{Only: "1,2,1,2", Timeout: 50 * time.Millisecond}, nil)
	want := "in the order 1,2, call 2 did not go on within 50ms. It may wait for a lock that another call holds at a checkpoint"
	if err == nil || !strings.Contains(err.Error(), want) {
		t.Error(err)
	}
	if took := time.Since(start); took < 50*time.Millisecond || took > 5*time.Second {
		t.Error(took)
	}
}

// A call that returns with the lock held leaves State waiting.
func TestExploreSeesAStateThatCannotBeRead(t *testing.T) {
	for want, state := range map[string]func(wait func()) map[string]any{
		"State did not return within 50ms. It may wait for a lock that a call never released": func(wait func()) map[string]any { wait(); return some() },
		"State panicked: ouch\ngoroutine ": func(func()) map[string]any { panic("ouch") },
		"State ended its goroutine":        func(func()) map[string]any { runtime.Goexit(); return nil },
	} {
		_, err := explore(func(tr *Tracer) System {
			var mu sync.Mutex
			reads := 0
			return System{
				State: func() map[string]any {
					if reads++; reads == 1 {
						return some()
					}
					return state(mu.Lock)
				},
				Calls: []Call{idle, OneStep("", func() bool { mu.Lock(); return false })},
			}
		}, ExploreOptions{Timeout: 50 * time.Millisecond}, fine)
		if err == nil || !strings.HasPrefix(err.Error(), "explore: in the order 1,2, "+want) {
			t.Error(err)
		}
	}
}

// A State that is only slow must not race with the failure that names it.
func TestExploreGivesUpOnASlowState(t *testing.T) {
	returned := make(chan struct{})
	_, err := explore(func(tr *Tracer) System {
		return System{Calls: []Call{idle, idle}, State: func() map[string]any {
			defer close(returned)
			time.Sleep(60 * time.Millisecond)
			return some()
		}}
	}, ExploreOptions{Timeout: 10 * time.Millisecond}, fine)
	if err == nil || !strings.HasPrefix(err.Error(), "explore: State did not return within 10ms.") {
		t.Error(err)
	}
	<-returned
	time.Sleep(10 * time.Millisecond)
}

// When an order is given up, the calls that wait at a checkpoint do nothing
// more. Their deferred functions would unlock what is not locked, which ends
// the test program.
func TestExploreLeavesStoppedCallsAlone(t *testing.T) {
	wentOn := make(chan struct{}, 1)
	_, err := explore(func(tr *Tracer) System {
		var mu sync.Mutex
		return System{State: some, Calls: []Call{
			OneStep("", func() bool {
				mu.Lock()
				defer mu.Unlock()
				defer func() { wentOn <- struct{}{} }()
				mu.Unlock()
				tr.Checkpoint(1)
				mu.Lock()
				return false
			}),
			OneStep("", func() bool { panic("ouch") }),
		}}
	}, ExploreOptions{Only: "1,2"}, nil)
	if err == nil || !strings.Contains(err.Error(), "call 2 panicked: ouch") {
		t.Error(err)
	}
	select {
	case <-wentOn:
		t.Error("the call went on")
	case <-time.After(50 * time.Millisecond):
	}
}

// Goroutines that the code starts itself cannot be put in order. They are
// refused, wherever they reach a checkpoint, and nothing hangs.
func TestExploreRefusesOtherGoroutines(t *testing.T) {
	for name, calls := range map[string]func(*Tracer) []Call{
		"two at once": func(tr *Tracer) []Call {
			return []Call{{Run: func() int {
				var both sync.WaitGroup
				for range 2 {
					both.Add(1)
					go func() { defer both.Done(); tr.Checkpoint(1) }()
				}
				both.Wait()
				return 0
			}}, idle}
		},
		"while its call waits for it": func(tr *Tracer) []Call {
			return []Call{{Run: func() int {
				reached := make(chan struct{})
				go func() { tr.Checkpoint(1); close(reached) }()
				<-reached
				return 0
			}}, idle}
		},
		"while its call is at a checkpoint": func(tr *Tracer) []Call {
			return []Call{{Run: func() int {
				go tr.Checkpoint(1)
				tr.Checkpoint(1)
				time.Sleep(time.Second)
				return 0
			}}, idle}
		},
		"after its call returned": func(tr *Tracer) []Call {
			ready := make(chan struct{})
			return []Call{
				{Run: func() int { go func() { <-ready; tr.Checkpoint(1) }(); return 0 }},
				{Run: func() int { close(ready); time.Sleep(time.Second); return 0 }},
			}
		},
	} {
		t.Run(name, func(t *testing.T) {
			_, err := explore(func(tr *Tracer) System {
				return System{State: some, Calls: calls(tr)}
			}, ExploreOptions{Timeout: 30 * time.Second}, fine)
			if err == nil || !strings.Contains(err.Error(), "is not alone: a goroutine that the code started reached a checkpoint") {
				t.Error(err)
			}
		})
	}
}

// A goroutine that outlives the last call is seen while State is read.
func TestExploreRefusesAGoroutineLeftBehind(t *testing.T) {
	_, err := explore(func(tr *Tracer) System {
		over, reached := make(chan struct{}), make(chan struct{})
		reads := 0
		return System{
			State: func() map[string]any {
				tr.Checkpoint(1) // Does nothing outside a call.
				if reads++; reads > 1 {
					close(over)
					<-reached
				}
				return some()
			},
			Calls: []Call{idle, {Run: func() int {
				go func() { <-over; tr.Checkpoint(1); close(reached) }()
				return 0
			}}},
		}
	}, ExploreOptions{}, fine)
	if err == nil || !strings.HasPrefix(err.Error(), "explore: in the order 1,2, a goroutine that the code started reached a checkpoint after the calls had returned") {
		t.Error(err)
	}
}

// Checkpoints count also with a tracer that the system made for itself.
func TestExploreStopsAtCheckpointsOfOtherTracers(t *testing.T) {
	got, err := explore(func(tr *Tracer) System {
		mine := tr.WithRun("mine")
		call := OneStep("", func() bool { mine.Checkpoint(1); tr.Step("s").Emit(); return true })
		return System{State: some, Calls: []Call{call, call}}
	}, ExploreOptions{}, fine)
	if err != nil || got != "orders of 2 calls that follow the model: 6" {
		t.Error(got, err)
	}
}

// What the orders before found is told, also when a later one stops.
func TestExploreTellsWhatItFoundBefore(t *testing.T) {
	system := func(tr *Tracer) System {
		stopped := false
		return System{State: some, Calls: []Call{
			OneStep("", func() bool {
				tr.Checkpoint(1)
				if stopped {
					panic("ouch")
				}
				tr.Step("s").Emit()
				return true
			}),
			OneStep("", func() bool { stopped = true; tr.Step("s").Emit(); return true }),
		}}
	}
	_, err := explore(system, ExploreOptions{}, func(string) (string, []string, error) { return "report\n", []string{"1,1,2"}, nil })
	if err == nil || !strings.HasPrefix(err.Error(), "explore: 1 of 1 orders fail.\nIn the order 1,1,2, where") ||
		strings.Contains(err.Error(), " is \n") ||
		!strings.Contains(err.Error(), "set Only: \"1,1,2\".\nThe next order was not tried to its end: in the order 1,2,1, call 1 panicked: ouch\n") {
		t.Error(err)
	}
	if _, err = explore(system, ExploreOptions{}, fine); err == nil || !strings.HasPrefix(err.Error(), "explore: in the order 1,2,1, call 1 panicked: ouch\n") {
		t.Error(err)
	}
}

// The orders of calls that take different ways, one of them only after
// another call.
func TestExploreTriesEveryOrder(t *testing.T) {
	var orders []string
	var logs string
	summary, err := explore(func(tr *Tracer) System {
		opened := false
		return System{State: some, Calls: []Call{
			{Run: func() int {
				tr.Checkpoint(7)
				opened = true
				tr.Step("open").Emit()
				tr.Step("prop").Emit()
				return 2
			}},
			OneStep("", func() bool {
				if !opened {
					return false
				}
				tr.Checkpoint(7)
				tr.Step("enter").Emit()
				return true
			}),
		}}
	}, ExploreOptions{}, func(log string) (string, []string, error) {
		logs = log
		for _, line := range strings.Split(strings.TrimSpace(log), "\n") {
			var e struct{ Qedo struct{ Run string } }
			if err := json.Unmarshal([]byte(line), &e); err != nil {
				t.Fatal(err)
			}
			if n := len(orders); n == 0 || orders[n-1] != e.Qedo.Run {
				orders = append(orders, e.Qedo.Run)
			}
		}
		return "", nil, nil
	})
	if err != nil || !strings.HasSuffix(summary, "model: 3; the code refused 2 of 6 calls, and whether the model allows them was not checked") {
		t.Error(summary, err)
	}
	if want := []string{"1,1,2,2", "1,2,1", "2,1,1"}; !reflect.DeepEqual(orders, want) {
		t.Error(orders)
	}
	want := `{"qedo":{"init":true,"run":"1,1,2,2","seq":0,"state":{"x":1}}}
{"qedo":{"run":"1,1,2,2","seq":1,"step":"open"}}
{"qedo":{"run":"1,1,2,2","seq":2,"step":"prop"}}
{"qedo":{"run":"1,1,2,2","seq":3,"step":"enter"}}
{"qedo":{"end":true,"run":"1,1,2,2","seq":4,"state":{"x":1}}}
{"qedo":{"init":true,"run":"1,2,1","seq":0,"state":{"x":1}}}
`
	if !strings.HasPrefix(logs, want) {
		t.Error(logs)
	}
}

func TestExploreCountsWhatItRuns(t *testing.T) {
	systems := 0
	system := func(tr *Tracer) System {
		systems++
		seen := false
		// The last order, 2,1, has no checkpoint. The others do.
		return System{State: some, Calls: []Call{
			OneStep("", func() bool {
				if !seen {
					tr.Checkpoint(1)
				}
				tr.Step("a").Emit()
				return true
			}),
			OneStep("", func() bool { seen = true; tr.Step("b").Emit(); return true }),
		}}
	}
	if got, err := explore(system, ExploreOptions{}, fine); err != nil || !strings.HasSuffix(got, ": 3") || systems != 3 {
		t.Error(got, systems, err)
	}
	if got, err := explore(system, ExploreOptions{Only: "1,2,1"}, fine); err != nil || got != "orders of 2 calls that follow the model: 1, because Only is set. The others were not tried" {
		t.Error(got, err)
	}
	refused := func(tr *Tracer) System {
		return System{State: some, Calls: []Call{
			OneStep("a", func() bool { tr.Checkpoint(1); tr.Step("a").Emit(); return true }),
			{Name: "b", Run: idle.Run},
		}}
	}
	if got, err := explore(refused, ExploreOptions{}, fine); err != nil ||
		got != "orders of 2 calls that follow the model: 3; the code refused call 2 (b) in every order; the code refused 3 of 6 calls, and whether the model allows them was not checked" {
		t.Error(got, err)
	}
	systems = 0
	if _, err := explore(system, ExploreOptions{Sample: 5}, fine); err != nil || systems != 5 {
		t.Error(systems, err)
	}
	runs := 0
	changes := func(tr *Tracer) System {
		runs++
		step := fmt.Sprint("run", runs)
		call := OneStep("", func() bool { tr.Checkpoint(1); tr.Step(step).Emit(); return true })
		return System{State: some, Calls: []Call{call, call}}
	}
	if _, err := explore(changes, ExploreOptions{Sample: 50}, fine); err == nil || !strings.Contains(err.Error(), " gave other events the second time. The code must do the same each time") {
		t.Error(err)
	}
	// A set may be written in any order.
	set := func(tr *Tracer) System {
		runs++
		members := []any{[]int{1, 2}, []int{3}}
		if runs%2 == 0 {
			members = []any{[]int{3}, []int{2, 1}}
		}
		call := OneStep("", func() bool { tr.Checkpoint(1); tr.Step("s").Set("m", members).Emit(); return true })
		return System{State: some, Calls: []Call{call, call}}
	}
	if _, err := explore(set, ExploreOptions{Sample: 50}, fine); err != nil {
		t.Error(err)
	}
	// Ten other orders are all named.
	failed := []string{"1,1,2"}
	for i := range 10 {
		failed = append(failed, strings.Repeat("2,", i)+"1")
	}
	_, err := explore(system, ExploreOptions{}, func(string) (string, []string, error) { return "", failed, nil })
	if err == nil || !strings.HasSuffix(err.Error(), "  2,2,2,2,2,2,2,2,2,1") {
		t.Error(err)
	}
}

// An answer that is not one is never a pass.
func TestVerifyRunsDoubtsTheCommand(t *testing.T) {
	if runtime.GOOS == "windows" {
		t.Skip("needs a shell")
	}
	wrong := `echo '  ✗ run "1,2" does not conform'; `
	for script, want := range map[string]string{
		"exit 0":               "",
		wrong + "exit 1":       "",
		wrong + "exit 0":       "(<nil>)",
		wrong + "exit 3":       "(exit status 3)",
		"echo why >&2; exit 1": "(exit status 1): why",
		"kill -9 $$; sleep 1":  "(signal: killed)",
		wrong + "kill -9 $$":   "(signal: killed)",
		"echo '  ✓ run \"1\"'": "",
		`echo '  ? run "2" could not be checked'; ` + wrong + "exit 1": "",
		`echo '  ? run "1,2" could not be checked'; exit 1`:            "",
	} {
		command := filepath.Join(t.TempDir(), "qedo")
		if err := os.WriteFile(command, []byte("#!/bin/sh\n"+script+"\n"), 0o700); err != nil {
			t.Fatal(err)
		}
		t.Setenv("QEDO", command)
		_, failed, err := verifyRuns("m.qed", "", "")
		if want == "" && (err != nil || (len(failed) == 1 && failed[0] == "1,2") != strings.HasSuffix(script, "exit 1")) {
			t.Error(script, failed, err)
		}
		if want != "" && (err == nil || !strings.Contains(err.Error(), want)) {
			t.Error(script, err)
		}
	}
	t.Setenv("QEDO", filepath.Join(t.TempDir(), "none"))
	if _, _, err := verifyRuns("m.qed", "", ""); err == nil {
		t.Error("no command, no error")
	}
}

func TestVerifyRunsNeedsAnAnswer(t *testing.T) {
	needQedo(t)
	_, _, err := verifyRuns("no-such.qed", "", "")
	if err == nil || !strings.Contains(err.Error(), "verify could not check the runs (exit status 2): no-such.qed: ") {
		t.Error(err)
	}
	command := os.Getenv("QEDO")
	t.Setenv("QEDO", "")
	t.Setenv("PATH", "")
	if _, _, err = verifyRuns(bankModel, "", ""); err == nil || !strings.Contains(err.Error(), "put it on the PATH") {
		t.Error(err)
	}
	// Found on the PATH.
	dir := t.TempDir()
	command, err = filepath.Abs(command)
	if err != nil {
		t.Fatal(err)
	}
	if err := os.Symlink(command, filepath.Join(dir, "qedo")); err != nil {
		t.Skip(err)
	}
	t.Setenv("PATH", dir)
	log := `{"qedo":{"init":true,"seq":0,"run":"1"}}` + "\n"
	text, failed, err := verifyRuns(bankModel, "", log)
	if err != nil || !reflect.DeepEqual(failed, []string{"1"}) || !strings.Contains(text, "may lack events") {
		t.Error(text, failed, err)
	}
	// One of several models in a file.
	log = `{"qedo":{"init":true,"seq":0,"run":"1","state":{"remaining":2}}}` + "\n" + `{"qedo":{"end":true,"seq":1,"run":"1","state":{"remaining":2}}}` + "\n"
	if _, failed, err := verifyRuns("examples/bank/bank.go", "BankLimit", log); err != nil || failed != nil {
		t.Error(failed, err)
	}
	if _, failed, err := verifyRuns("examples/bank/bank.go", "", log); err == nil && failed == nil {
		t.Error("the default model accepts it")
	}
	// A folder for the log that cannot be made.
	t.Setenv("TMPDIR", filepath.Join(dir, "none"))
	if _, _, err := verifyRuns(bankModel, "", log); err == nil && runtime.GOOS != "windows" {
		t.Error("no error")
	}
}
