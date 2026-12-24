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
	"runtime"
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
	Calls []Call
	// State returns the model's variables by name. It is read before the
	// first call and after the last one.
	State func() map[string]any
}

// A Call is one call of the code. It runs in a goroutine of its own.
type Call struct {
	// Name says in a failure which call it is, as "Teller 1".
	Name string
	// Run makes the call and returns how many steps of the model it took: 0
	// if the code refused. It must have logged that many.
	Run func() int
}

// OneStep is a call that takes one step if it returns true, and none if it
// returns false.
func OneStep(name string, run func() bool) Call {
	return Call{Name: name, Run: func() int {
		if run() {
			return 1
		}
		return 0
	}}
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
// same order always gives the same run. So a call must not wait for something
// that only another call does, and goroutines that the code starts itself must
// not reach a checkpoint.
//
// Explore needs the qedo command: the one that the environment variable QEDO
// names, or qedo on the PATH.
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
	names []string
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
	if opts.Timeout == 0 {
		opts.Timeout = 10 * time.Second
	}
	if opts.Max < 0 || opts.Sample < 0 || opts.Timeout < 0 {
		return "", errors.New("explore: Max, Sample and Timeout may not be negative")
	}
	if opts.Only != "" && opts.Sample > 0 {
		return "", errors.New("explore: set only one of Only and Sample")
	}
	runs, whole, stopped := walk(newSystem, opts)
	if stopped != nil && len(runs) == 0 {
		return "", fmt.Errorf("explore: %w", stopped)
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
		err := describeFailure(runs, failed, logs, verify)
		if stopped != nil {
			err = fmt.Errorf("%w\nThe next order was not tried to its end: %w", err, stopped)
		}
		return "", err
	}
	if stopped != nil {
		return "", fmt.Errorf("explore: %w", stopped)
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
	best, fewest := orderRun{}, 0
	var others []string
	for _, r := range runs {
		name := token(r.order)
		if !slices.Contains(failed, name) {
			continue
		}
		if n := switches(r.order); best.order == nil || n < fewest {
			best, fewest = r, n
		}
	}
	order := token(best.order)
	for _, name := range failed {
		if name != order {
			others = append(others, name)
		}
	}
	report, _, err := verify(logs[order])
	if err != nil {
		return fmt.Errorf("explore: %w", err)
	}
	var b strings.Builder
	fmt.Fprintf(&b, "explore: %d of %d orders do not follow the model.\n", len(failed), len(runs))
	fmt.Fprintf(&b, "In the order %s, where each number is a call that runs up to its next checkpoint or its end:\n", order)
	for i, name := range best.names {
		if name != "" {
			fmt.Fprintf(&b, "  %d is %s\n", i+1, name)
		}
	}
	b.WriteString(report)
	fmt.Fprintf(&b, "To run only this order, set Only: %q.", order)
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
		if err != nil {
			return nil, false, err
		}
		if len(r.order) != len(order) {
			return nil, false, fmt.Errorf("the calls ended before the order %s did", opts.Only)
		}
		return []orderRun{r}, true, nil
	}
	if opts.Sample > 0 {
		draw := rand.New(rand.NewSource(opts.Seed))
		seen := map[string]bool{}
		for i := 0; i < opts.Sample; i++ {
			r, err := runOrder(newSystem, opts, func(_ int, live []int) (int, error) {
				return live[draw.Intn(len(live))], nil
			})
			if err != nil {
				return runs, false, err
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
				return 0, errors.New("the same order of calls did not end or stop at the same places twice. The code must do the same each time, so it cannot depend on clocks, random numbers or goroutines of its own")
			}
			if at < len(prefix) {
				return prefix[at], nil
			}
			return live[0], nil
		})
		if err != nil {
			return runs, false, err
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

// A signal says why a call stopped.
type signal struct {
	// done is set when the call returned, after so many steps.
	done  bool
	steps int
	// problem is set when the call can never return.
	problem string
}

const notAlone = "is not alone: a goroutine that the code started reached a checkpoint. Only the goroutine of the call itself may"

// A conductor lets one call run at a time.
type conductor struct {
	mu sync.Mutex
	// running is the call that was let on last, or -1 between the calls.
	running int
	// stray is set when another goroutine than that of the call that is
	// running reached a checkpoint.
	stray bool
	// goroutines holds the goroutine of each call.
	goroutines []string
	gates      []chan struct{}
	signals    chan signal
	stop       chan struct{}
}

// goroutine names the goroutine that calls it: the "goroutine 12" that a
// stack trace starts with. Go has no other way to tell them apart.
func goroutine() string {
	var trace [40]byte
	name, _, _ := strings.Cut(string(trace[:runtime.Stack(trace[:], false)]), " [")
	return name
}

func (c *conductor) tell(s signal) {
	select {
	case c.signals <- s:
	case <-c.stop:
	}
}

// wait returns when the call is let on. When the order is given up, it ends
// the goroutine: a panic could be caught by the code, which would carry on.
func (c *conductor) wait(call int) {
	select {
	case <-c.gates[call]:
	case <-c.stop:
		runtime.Goexit()
	}
}

// checkpoint stops the call that is running. The number that the code gives
// is not needed: no other call can be here.
func (c *conductor) checkpoint(int) {
	c.mu.Lock()
	call := c.running
	stray := call >= 0 && c.goroutines[call] != goroutine()
	c.stray = c.stray || stray
	c.mu.Unlock()
	switch {
	case call < 0: // State is being read.
	case stray:
		c.tell(signal{})
		runtime.Goexit()
	default:
		c.tell(signal{})
		c.wait(call)
	}
}

// let lets a call run up to its next checkpoint or its end.
func (c *conductor) let(call int, timeout time.Duration) signal {
	c.mu.Lock()
	c.running = call
	c.mu.Unlock()
	c.gates[call] <- struct{}{}
	timer := time.NewTimer(timeout)
	defer timer.Stop()
	select {
	case s := <-c.signals:
		c.mu.Lock()
		defer c.mu.Unlock()
		if c.stray {
			s.problem = notAlone
		}
		return s
	case <-timer.C:
		return signal{problem: fmt.Sprintf("did not go on within %v. It waits for something that only another call can do, such as releasing a lock that is held at a checkpoint: move that checkpoint out of the lock. Calls that wait for each other cannot be explored", timeout)}
	}
}

// start prepares the goroutine of a call, which waits to be let on.
func (c *conductor) start(i int, run func() int) {
	go func() {
		c.goroutines[i] = goroutine()
		c.wait(i)
		end := signal{problem: "ended its goroutine"}
		defer func() {
			if cause := recover(); cause != nil {
				end.problem = fmt.Sprintf("panicked: %v", cause)
			}
			c.tell(end)
		}()
		n := run()
		end = signal{done: true, steps: n}
	}()
}

// runOrder makes a new system and runs its calls, one at a time. choose picks
// the call to let on among those that are live, from the lowest number.
func runOrder(newSystem func(*Tracer) System, opts ExploreOptions, choose func(at int, live []int) (int, error)) (r orderRun, err error) {
	log := &tally{}
	tracer := NewTracer(log)
	system := newSystem(tracer)
	if len(system.Calls) == 0 {
		return r, errors.New("the system has no Calls")
	}
	if system.State == nil {
		return r, errors.New("the system has no State. Without the values, a lost update would look right")
	}
	boundary := func(e *Event) error {
		state := system.State()
		if len(state) == 0 {
			return errors.New("State returned no variables. Without the values, a lost update would look right")
		}
		for name, value := range state {
			e.Set(name, value)
		}
		e.Emit()
		return nil
	}
	if err := boundary(tracer.Init()); err != nil {
		return r, err
	}
	if log.take() != 1 {
		return r, errors.New("the system logged an event before its first call; Explore logs the initial and the final state itself")
	}

	c := &conductor{
		running:    -1,
		goroutines: make([]string, len(system.Calls)),
		signals:    make(chan signal),
		stop:       make(chan struct{}),
	}
	defer close(c.stop)
	var live []int
	for i, call := range system.Calls {
		live = append(live, i)
		r.names = append(r.names, call.Name)
		c.gates = append(c.gates, make(chan struct{}))
	}
	tracer.checkpoint = c.checkpoint
	for i, call := range system.Calls {
		c.start(i, call.Run)
	}

	logged := make([]int, len(system.Calls))
	for len(live) > 0 {
		call, err := choose(len(r.order), slices.Clone(live))
		if err != nil {
			return r, err
		}
		r.live = append(r.live, slices.Clone(live))
		r.order = append(r.order, call)
		wrong := func(format string, args ...any) error {
			who := fmt.Sprintf("call %d", call+1)
			if name := r.names[call]; name != "" {
				who += " (" + name + ")"
			}
			return fmt.Errorf("in the order %s, %s %s", token(r.order), who, fmt.Sprintf(format, args...))
		}
		got := c.let(call, opts.Timeout)
		logged[call] += log.take()
		if got.problem != "" {
			return r, wrong("%s", got.problem)
		}
		if !got.done {
			continue
		}
		live = slices.DeleteFunc(live, func(c int) bool { return c == call })
		if got.steps > 0 {
			r.accepted++
		}
		if logged[call] != got.steps {
			return r, wrong("took %s, but it logged %d", steps(got.steps), logged[call])
		}
	}
	c.mu.Lock()
	c.running = -1
	c.mu.Unlock()
	if err := boundary(tracer.End()); err != nil {
		return r, err
	}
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
