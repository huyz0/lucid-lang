package qedo

import (
	"encoding/json"
	"errors"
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
			s.Calls = append(s.Calls, func() bool { return b.transfer(teller) })
		}
		return s
	}
}

// check explores with the real command.
func check(model string, newSystem func(*Tracer) System, opts ExploreOptions) (string, error) {
	return explore(newSystem, opts, func(log string) (string, []string, error) { return verifyRuns(model, log) })
}

func TestExploreFindsTheRace(t *testing.T) {
	needQedo(t)
	_, err := check(bankModel, bank(false, 30, 1, 2), ExploreOptions{})
	if err == nil {
		t.Fatal("no race found")
	}
	for _, want := range []string{
		"explore: 4 of 6 orders do not follow the model.\nIn the order 1,2,2,1, where",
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

// A test that cannot tell anything fails.
func TestExploreNeedsSomethingToCheck(t *testing.T) {
	fine := func(string) (string, []string, error) { return "", nil, nil }
	race := func(string) (string, []string, error) { return "report\n", []string{"1,1,2,2"}, nil }
	logs := func(tr *Tracer, n int) func() bool {
		return func() bool {
			for range n {
				tr.Step("s").Emit()
			}
			tr.Checkpoint(0)
			return true
		}
	}
	system := func(calls func(tr *Tracer) []func() bool) func(*Tracer) System {
		return func(tr *Tracer) System { return System{Calls: calls(tr)} }
	}
	one := func(n int) func(*Tracer) System {
		return system(func(tr *Tracer) []func() bool { return []func() bool{logs(tr, n), logs(tr, n)} })
	}
	round := 0
	cases := []struct {
		system func(*Tracer) System
		opts   ExploreOptions
		verify func(string) (string, []string, error)
		want   string
	}{
		{one(1), ExploreOptions{Max: 5}, fine, "more than 5 orders; the first 5 follow the model"},
		{one(1), ExploreOptions{Max: 5}, race, "explore: 1 of 5 orders do not follow the model.\nIn the order 1,1,2,2, where each number is a call that runs up to its next checkpoint or its end:\nreport\nTo run only"},
		{one(1), ExploreOptions{Max: -1}, fine, "may not be negative"},
		{one(1), ExploreOptions{Sample: -1}, fine, "may not be negative"},
		{one(1), ExploreOptions{Steps: -1}, fine, "may not be negative"},
		{one(1), ExploreOptions{Timeout: -1}, fine, "may not be negative"},
		{one(1), ExploreOptions{Only: "1,1,2,2", Sample: 1}, fine, "only one of Only and Sample"},
		{one(1), ExploreOptions{Only: "1,x"}, fine, `"1,x" is not an order of calls`},
		{one(1), ExploreOptions{Only: "0,1"}, fine, `"0,1" is not an order of calls`},
		{one(1), ExploreOptions{Only: "1,1,1,2,2"}, fine, "the calls cannot run in the order 1,1,1,2,2"},
		{one(1), ExploreOptions{Only: "1,1,2"}, fine, "the calls cannot run in the order 1,1,2"},
		{one(1), ExploreOptions{Only: "1,1,2,2,1"}, fine, "the calls ended before the order 1,1,2,2,1 did"},
		{one(1), ExploreOptions{}, func(string) (string, []string, error) { return "", nil, errors.New("no command") }, "explore: no command"},
		{one(0), ExploreOptions{}, fine, "in the order 1,1, call 1 was accepted, so it should log 1 step, but it logged 0"},
		{one(3), ExploreOptions{Steps: 2}, fine, "so it should log 2 steps, but it logged 3"},
		{system(func(tr *Tracer) []func() bool {
			return []func() bool{func() bool { tr.Step("s").Emit(); return false }}
		}), ExploreOptions{}, fine, "call 1 was refused, so it should log 0 steps, but it logged 1"},
		{system(func(tr *Tracer) []func() bool {
			return []func() bool{func() bool { tr.Checkpoint(0); return false }}
		}), ExploreOptions{}, fine, "the code refused every call in every order"},
		{system(func(tr *Tracer) []func() bool {
			return []func() bool{func() bool { tr.Step("s").Emit(); return true }}
		}), ExploreOptions{}, fine, "no call reached a checkpoint"},
		{system(func(tr *Tracer) []func() bool { return nil }), ExploreOptions{}, fine, "the system has no calls"},
		{system(func(tr *Tracer) []func() bool {
			tr.Init().Emit()
			return []func() bool{logs(tr, 1)}
		}), ExploreOptions{}, fine, "logged an event before its first call"},
		{system(func(tr *Tracer) []func() bool {
			return []func() bool{logs(tr, 1), func() bool { panic("ouch") }}
		}), ExploreOptions{}, fine, "in the order 1,1,2, call 2 panicked: ouch"},
		{system(func(tr *Tracer) []func() bool {
			return []func() bool{func() bool { runtime.Goexit(); return true }}
		}), ExploreOptions{}, fine, "in the order 1, call 1 ended its goroutine"},
		{system(func(tr *Tracer) []func() bool {
			round++
			if round > 1 {
				return []func() bool{func() bool { return false }, logs(tr, 1)}
			}
			return []func() bool{logs(tr, 1), logs(tr, 1)}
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
	var released sync.WaitGroup
	released.Add(1)
	system := func(tr *Tracer) System {
		var mu sync.Mutex
		call := func() bool {
			mu.Lock()
			defer mu.Unlock()
			tr.Checkpoint(1)
			tr.Step("s").Emit()
			return true
		}
		return System{Calls: []func() bool{
			func() bool { defer released.Done(); return call() },
			call,
		}}
	}
	start := time.Now()
	_, err := explore(system, ExploreOptions{Only: "1,2,1,2", Timeout: 50 * time.Millisecond}, nil)
	want := "in the order 1,2, call 2 did not go on within 50ms. It may wait for a lock"
	if err == nil || !strings.Contains(err.Error(), want) {
		t.Error(err)
	}
	if took := time.Since(start); took < 50*time.Millisecond || took > 5*time.Second {
		t.Error(took)
	}
	// The calls that wait at a checkpoint are let go.
	released.Wait()
}

// The orders of calls that take different ways, one of them only after
// another call.
func TestExploreTriesEveryOrder(t *testing.T) {
	var orders []string
	var logs string
	summary, err := explore(func(tr *Tracer) System {
		opened := false
		return System{Calls: []func() bool{
			func() bool {
				tr.Checkpoint(7)
				opened = true
				tr.Step("open").Emit()
				return true
			},
			func() bool {
				if !opened {
					return false
				}
				tr.Checkpoint(7)
				tr.Step("enter").Emit()
				return true
			},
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
	want := `{"qedo":{"init":true,"run":"1,1,2,2","seq":0}}
{"qedo":{"run":"1,1,2,2","seq":1,"step":"open"}}
{"qedo":{"run":"1,1,2,2","seq":2,"step":"enter"}}
{"qedo":{"end":true,"run":"1,1,2,2","seq":3}}
{"qedo":{"init":true,"run":"1,2,1","seq":0}}
`
	if !strings.HasPrefix(logs, want) {
		t.Error(logs)
	}
}

func TestExploreCountsWhatItRuns(t *testing.T) {
	fine := func(string) (string, []string, error) { return "", nil, nil }
	systems := 0
	system := func(tr *Tracer) System {
		systems++
		seen := false
		// The last order, 2,1, has no checkpoint. The others do.
		return System{Calls: []func() bool{
			func() bool {
				if !seen {
					tr.Checkpoint(1)
				}
				tr.Step("a").Emit()
				return true
			},
			func() bool { seen = true; tr.Step("b").Emit(); return true },
		}}
	}
	if got, err := explore(system, ExploreOptions{}, fine); err != nil || !strings.HasSuffix(got, ": 3") || systems != 3 {
		t.Error(got, systems, err)
	}
	systems = 0
	if _, err := explore(system, ExploreOptions{Sample: 5}, fine); err != nil || systems != 5 {
		t.Error(systems, err)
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
	} {
		command := filepath.Join(t.TempDir(), "qedo")
		if err := os.WriteFile(command, []byte("#!/bin/sh\n"+script+"\n"), 0o700); err != nil {
			t.Fatal(err)
		}
		t.Setenv("QEDO", command)
		_, failed, err := verifyRuns("m.qed", "")
		if want == "" && (err != nil || (len(failed) == 1) != strings.HasSuffix(script, "exit 1")) {
			t.Error(script, failed, err)
		}
		if want != "" && (err == nil || !strings.Contains(err.Error(), want)) {
			t.Error(script, err)
		}
	}
	t.Setenv("QEDO", filepath.Join(t.TempDir(), "none"))
	if _, _, err := verifyRuns("m.qed", ""); err == nil {
		t.Error("no command, no error")
	}
}

func TestVerifyRunsNeedsAnAnswer(t *testing.T) {
	needQedo(t)
	_, _, err := verifyRuns("no-such.qed", "")
	if err == nil || !strings.Contains(err.Error(), "verify could not check the runs (exit status 2): no-such.qed: ") {
		t.Error(err)
	}
	command := os.Getenv("QEDO")
	t.Setenv("QEDO", "")
	t.Setenv("PATH", "")
	if _, _, err = verifyRuns(bankModel, ""); err == nil || !strings.Contains(err.Error(), "put it on the PATH") {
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
	text, failed, err := verifyRuns(bankModel, log)
	if err != nil || !reflect.DeepEqual(failed, []string{"1"}) || !strings.Contains(text, "may lack events") {
		t.Error(text, failed, err)
	}
	// A folder for the log that cannot be made.
	t.Setenv("TMPDIR", filepath.Join(dir, "none"))
	if _, _, err := verifyRuns(bankModel, log); err == nil && runtime.GOOS != "windows" {
		t.Error("no error")
	}
}
