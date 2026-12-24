package qedo

import (
	"encoding/json"
	"errors"
	"fmt"
	"math/rand"
	"os"
	"os/exec"
	"path/filepath"
	"regexp"
	"slices"
	"strconv"
	"strings"
	"sync"
	"testing"
	"time"
)

// A System is one fresh copy of the code under test, and the calls that
// happen at the same time.
type System struct {
	// Calls run in goroutines of their own. A call returns false if the code
	// refused it, and then it must not have logged a step.
	Calls []func() bool
	// State returns the model's variables by name. It is read before the
	// first call and after the last one, and it may be nil.
	State func() map[string]any
}

// ExploreOptions changes how [Explore] works. The zero value tries every
// order.
type ExploreOptions struct {
	// Max is how many orders to try at most: 1000 if 0. Explore fails if
	// there are more, unless Sample is set.
	Max int
	// Sample tries this many random orders instead of all.
	Sample int
	// Seed changes which orders Sample draws.
	Seed int64
	// Only tries a single order, as a failure names it.
	Only string
	// Steps is how many steps an accepted call logs: 1 if 0. A call that
	// logs another number fails the test.
	Steps int
	// Timeout is how long a call may take between two checkpoints: 10
	// seconds if 0.
	Timeout time.Duration
}

// Explore looks for a race. It runs the calls of a system in every order that
// their checkpoints allow, each time on a new system, and checks with
// `qedo verify` that every run follows the model. It fails the test with one
// of the orders that do not.
//
// The code logs its steps with the tracer it is given, and calls
// [Tracer.Checkpoint] where another goroutine may come in between, outside
// any lock. Only one call runs at a time, up to its next checkpoint, so the
// same order always gives the same run. Explore needs the qedo command: the
// one that the environment variable QEDO names, or qedo on the PATH.
func Explore(t testing.TB, model string, newSystem func(*Tracer) System, opts ExploreOptions) {
	t.Helper()
	summary, err := explore(newSystem, opts, func(log string) (string, []string, error) {
		return verifyRuns(model, log)
	})
	if err != nil {
		t.Fatal(err)
	}
	t.Log(summary)
}

// orderRun is what happened in one order.
type orderRun struct {
	// order holds the calls that were let on, one after the other, from 0.
	order []int
	// live holds the calls that could have been let on at each place.
	live     [][]int
	accepted int
	log      string
}

// token names an order by the numbers of its calls, from 1.
func token(order []int) string {
	words := make([]string, len(order))
	for i, call := range order {
		words[i] = strconv.Itoa(call + 1)
	}
	return strings.Join(words, ",")
}

// switches counts how often an order leaves a call that has more to do.
func switches(order []int) int {
	n := 0
	for i := 1; i < len(order); i++ {
		if order[i] != order[i-1] {
			n++
		}
	}
	return n
}

func explore(newSystem func(*Tracer) System, opts ExploreOptions, verify func(log string) (string, []string, error)) (string, error) {
	if opts.Max == 0 {
		opts.Max = 1000
	}
	if opts.Steps == 0 {
		opts.Steps = 1
	}
	if opts.Timeout == 0 {
		opts.Timeout = 10 * time.Second
	}
	if opts.Max < 0 || opts.Sample < 0 || opts.Steps < 0 || opts.Timeout < 0 {
		return "", errors.New("explore: Max, Sample, Steps and Timeout may not be negative")
	}
	if opts.Only != "" && opts.Sample > 0 {
		return "", errors.New("explore: set only one of Only and Sample")
	}
	runs, whole, err := walk(newSystem, opts)
	if err != nil {
		return "", fmt.Errorf("explore: %w", err)
	}
	logs := map[string]string{}
	accepted, refused, checkpoints := 0, 0, 0
	var all strings.Builder
	for _, r := range runs {
		calls := len(r.live[0])
		accepted += r.accepted
		refused += calls - r.accepted
		checkpoints += len(r.order) - calls
		logs[token(r.order)] = r.log
		all.WriteString(r.log)
	}
	_, failed, err := verify(all.String())
	if err != nil {
		return "", fmt.Errorf("explore: %w", err)
	}
	if len(failed) > 0 {
		return "", describeFailure(runs, failed, logs, verify)
	}
	// Whatever could make a pass worthless is a failure.
	switch {
	case !whole:
		return "", fmt.Errorf("explore: there are more than %d orders; the first %d follow the model. Raise Max, make fewer calls, or set Sample", opts.Max, opts.Max)
	case accepted == 0:
		return "", errors.New("explore: the code refused every call in every order, so nothing was checked")
	case checkpoints == 0:
		return "", errors.New("explore: no call reached a checkpoint, so each ran as a whole and no race could show. Call Checkpoint where another goroutine may come in between")
	}
	summary := fmt.Sprintf("orders of %d calls that follow the model: %d", len(runs[0].live[0]), len(runs))
	if opts.Sample > 0 {
		summary += fmt.Sprintf(", from %d random draws, not all that are possible", opts.Sample)
	}
	if refused > 0 {
		summary += fmt.Sprintf("; the code refused %d of %d calls, and whether the model allows them was not checked", refused, refused+accepted)
	}
	return summary, nil
}

// describeFailure shows the failing order with the fewest switches between
// calls, which is the easiest to follow, and names some of the others.
func describeFailure(runs []orderRun, failed []string, logs map[string]string, verify func(string) (string, []string, error)) error {
	best, fewest := "", 0
	var others []string
	for _, r := range runs {
		name := token(r.order)
		if !slices.Contains(failed, name) {
			continue
		}
		if n := switches(r.order); best == "" || n < fewest {
			best, fewest = name, n
		}
	}
	for _, name := range failed {
		if name != best {
			others = append(others, name)
		}
	}
	report, _, err := verify(logs[best])
	if err != nil {
		return fmt.Errorf("explore: %w", err)
	}
	var b strings.Builder
	fmt.Fprintf(&b, "explore: %d of %d orders do not follow the model.\n", len(failed), len(runs))
	fmt.Fprintf(&b, "In the order %s, where each number is a call that runs up to its next checkpoint or its end:\n%s", best, report)
	fmt.Fprintf(&b, "To run only this order, set Only: %q.", best)
	if len(others) > 0 {
		const shown = 10
		fmt.Fprintf(&b, "\nOther orders that fail: %s", strings.Join(others[:min(shown, len(others))], "  "))
		if len(others) > shown {
			fmt.Fprintf(&b, "  and %d more", len(others)-shown)
		}
	}
	return errors.New(b.String())
}

// walk runs the orders that the options ask for. whole tells whether they
// were all tried.
func walk(newSystem func(*Tracer) System, opts ExploreOptions) (runs []orderRun, whole bool, err error) {
	if opts.Only != "" {
		order, err := parseOrder(opts.Only)
		if err != nil {
			return nil, false, err
		}
		r, err := runOrder(newSystem, opts, func(at int, live []int) (int, error) {
			if at >= len(order) || !slices.Contains(live, order[at]) {
				return 0, fmt.Errorf("the calls cannot run in the order %s", opts.Only)
			}
			return order[at], nil
		})
		if err == nil && len(r.order) != len(order) {
			err = fmt.Errorf("the calls ended before the order %s did", opts.Only)
		}
		return []orderRun{r}, true, err
	}
	if opts.Sample > 0 {
		draw := rand.New(rand.NewSource(opts.Seed))
		seen := map[string]bool{}
		for i := 0; i < opts.Sample; i++ {
			r, err := runOrder(newSystem, opts, func(_ int, live []int) (int, error) {
				return live[draw.Intn(len(live))], nil
			})
			if err != nil {
				return nil, false, err
			}
			if name := token(r.order); !seen[name] {
				seen[name] = true
				runs = append(runs, r)
			}
		}
		return runs, true, nil
	}
	// Every order: take the first call that is live, and in the next run
	// another call at the last place that has one left to try.
	var prefix []int
	var known [][]int
	for len(runs) < opts.Max {
		r, err := runOrder(newSystem, opts, func(at int, live []int) (int, error) {
			if at < len(known) && !slices.Equal(known[at], live) {
				return 0, errors.New("the same order of calls did not end or stop at the same places twice. The code must do the same each time: no clocks, random numbers or goroutines of its own")
			}
			if at < len(prefix) {
				return prefix[at], nil
			}
			return live[0], nil
		})
		if err != nil {
			return nil, false, err
		}
		runs = append(runs, r)
		at := len(r.order) - 1
		for at >= 0 && r.order[at] == r.live[at][len(r.live[at])-1] {
			at--
		}
		if at < 0 {
			return runs, true, nil
		}
		next := r.live[at][slices.Index(r.live[at], r.order[at])+1]
		prefix = append(slices.Clone(r.order[:at]), next)
		known = r.live[:at+1]
	}
	return runs, false, nil
}

func parseOrder(text string) ([]int, error) {
	var order []int
	for _, word := range strings.Split(text, ",") {
		n, err := strconv.Atoi(strings.TrimSpace(word))
		if err != nil || n < 1 {
			return nil, fmt.Errorf("%q is not an order of calls such as 1,2,1,2", text)
		}
		order = append(order, n-1)
	}
	return order, nil
}

// tally passes events on and counts them.
type tally struct {
	Memory
	mu sync.Mutex
	n  int
}

func (c *tally) Emit(event json.RawMessage) {
	c.mu.Lock()
	c.n++
	c.mu.Unlock()
	c.Memory.Emit(event)
}

func (c *tally) take() int {
	c.mu.Lock()
	defer c.mu.Unlock()
	n := c.n
	c.n = 0
	return n
}

// A signal says why the running call stopped.
type signal struct {
	// done is set when the call returned.
	done, accepted bool
	// problem is set when it can never return.
	problem string
}

// runOrder makes a new system and runs its calls, one at a time. choose picks
// the call to let on among those that are live, from the lowest number.
func runOrder(newSystem func(*Tracer) System, opts ExploreOptions, choose func(at int, live []int) (int, error)) (r orderRun, err error) {
	log := &tally{}
	tracer := NewTracer(log)
	system := newSystem(tracer)
	if len(system.Calls) == 0 {
		return r, errors.New("the system has no calls")
	}
	boundary := func(e *Event) {
		if system.State != nil {
			for name, value := range system.State() {
				e.Set(name, value)
			}
		}
		e.Emit()
	}
	boundary(tracer.Init())
	if log.take() != 1 {
		return r, errors.New("the system logged an event before its first call; Explore logs the initial and the final state itself")
	}

	// Only the call that was let on last can be running, so a checkpoint
	// belongs to it, whatever number the code gives.
	var running int
	signals := make(chan signal)
	gates := make([]chan struct{}, len(system.Calls))
	stop := make(chan struct{})
	defer close(stop)
	wait := func(call int) bool {
		select {
		case <-gates[call]:
			return true
		case <-stop:
			return false
		}
	}
	tell := func(s signal) {
		select {
		case signals <- s:
		case <-stop:
		}
	}
	tracer.checkpoint = func(int) {
		call := running
		if call < 0 {
			return // State is being read.
		}
		tell(signal{})
		if !wait(call) {
			panic("the order was given up")
		}
	}
	live := make([]int, len(system.Calls))
	for i, call := range system.Calls {
		live[i] = i
		gates[i] = make(chan struct{})
		go func() {
			if !wait(i) {
				return
			}
			end := signal{problem: "ended its goroutine"}
			defer func() {
				if cause := recover(); cause != nil {
					end = signal{problem: fmt.Sprintf("panicked: %v", cause)}
				}
				tell(end)
			}()
			accepted := call()
			end = signal{done: true, accepted: accepted}
		}()
	}

	logged := make([]int, len(system.Calls))
	for len(live) > 0 {
		call, err := choose(len(r.order), slices.Clone(live))
		if err != nil {
			return r, err
		}
		r.live = append(r.live, slices.Clone(live))
		r.order = append(r.order, call)
		running = call
		gates[call] <- struct{}{}
		timer := time.NewTimer(opts.Timeout)
		var got signal
		select {
		case got = <-signals:
		case <-timer.C:
			return r, fmt.Errorf("in the order %s, call %d did not go on within %v. It may wait for a lock that another call holds at a checkpoint: move that checkpoint out of the lock", token(r.order), call+1, opts.Timeout)
		}
		timer.Stop()
		logged[call] += log.take()
		if got.problem != "" {
			return r, fmt.Errorf("in the order %s, call %d %s", token(r.order), call+1, got.problem)
		}
		if !got.done {
			continue
		}
		live = slices.DeleteFunc(live, func(c int) bool { return c == call })
		want, what := 0, "was refused"
		if got.accepted {
			r.accepted++
			want, what = opts.Steps, "was accepted"
		}
		if logged[call] != want {
			return r, fmt.Errorf("in the order %s, call %d %s, so it should log %s, but it logged %d", token(r.order), call+1, what, steps(want), logged[call])
		}
	}
	running = -1
	boundary(tracer.End())
	r.log, err = named(log.Events(), token(r.order))
	return r, err
}

func steps(n int) string {
	if n == 1 {
		return "1 step"
	}
	return fmt.Sprintf("%d steps", n)
}

// named writes events as a log of the run with this name, which is known only
// when the run is over.
func named(events []json.RawMessage, run string) (string, error) {
	var b strings.Builder
	for _, raw := range events {
		var e map[string]json.RawMessage
		if err := json.Unmarshal(raw, &e); err != nil {
			return "", err
		}
		e["run"] = marshal(run)
		b.Write(record(marshal(e)))
	}
	return b.String(), nil
}

var failedRun = regexp.MustCompile(`(?m)^  [✗?] run "([0-9,]+)" `)

// verifyRuns checks a log with the qedo command. It returns the text of the
// result and the names of the runs that fail.
func verifyRuns(model, log string) (text string, failed []string, err error) {
	command := os.Getenv("QEDO")
	if command == "" {
		if command, err = exec.LookPath("qedo"); err != nil {
			return "", nil, errors.New("the qedo command is needed to check the runs: put it on the PATH, or name it in the environment variable QEDO")
		}
	}
	dir, err := os.MkdirTemp("", "qedo-explore")
	if err != nil {
		return "", nil, err
	}
	defer os.RemoveAll(dir)
	path := filepath.Join(dir, "explore.log")
	if err := os.WriteFile(path, []byte(log), 0o600); err != nil {
		return "", nil, err
	}
	var mistakes strings.Builder
	cmd := exec.Command(command, "verify", "--complete", model, path)
	cmd.Stderr = &mistakes
	out, err := cmd.Output()
	for _, m := range failedRun.FindAllStringSubmatch(string(out), -1) {
		failed = append(failed, m[1])
	}
	var exit *exec.ExitError
	switch {
	case err == nil && len(failed) == 0:
		return string(out), nil, nil
	case errors.As(err, &exit) && exit.ExitCode() == 1 && len(failed) > 0:
		// The file is gone when the text is read.
		return strings.ReplaceAll(string(out), path, "the log"), failed, nil
	}
	return "", nil, fmt.Errorf("%s verify could not check the runs (%v): %s%s", command, err, out, mistakes.String())
}
