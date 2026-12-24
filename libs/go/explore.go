package qedo

import (
	"bytes"
	"encoding/json"
	"errors"
	"fmt"
	"math/rand"
	"os"
	"os/exec"
	"path/filepath"
	"regexp"
	"runtime"
	"runtime/debug"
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
	// State returns every variable of the model by name. It is read before
	// the first call and after the last one. A variable that it leaves out is
	// checked only where a step logs it.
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
	// Timeout is how long a call may take between two checkpoints, and how
	// long State may take: 10 seconds if 0.
	Timeout time.Duration
	// Model names the model, if the file has several.
	Model string
}

// Explore looks for a race. It runs the calls of a system in every order that
// their checkpoints allow, each time on a new system, and checks with
// `qedo verify` that every run follows the model. It fails the test with one
// of the orders that do not.
//
// The code logs its steps with the tracer it is given, and calls
// [Tracer.Checkpoint] where another goroutine may come in between, outside
// any lock. Only one call runs at a time, up to its next checkpoint. The code
// must do the same each time: it cannot depend on clocks, random numbers or
// anything that outlives one order, such as a package variable. A call must not
// wait for something that only another call does, and goroutines that the
// code starts itself must not reach a checkpoint.
//
// Explore finds orders of steps that the model does not allow, not data races:
// to the race detector, calls that run one at a time are always in order. Test
// for those with calls that really run at the same time, under `go test -race`.
//
// Explore needs the qedo command: the one that the environment variable QEDO
// names, or qedo on the PATH.
func Explore(t testing.TB, model string, newSystem func(*Tracer) System, opts ExploreOptions) {
	t.Helper()
	summary, err := explore(newSystem, opts, func(log string) (string, []string, error) {
		return verifyRuns(model, opts.Model, log)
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
	live [][]int
	// steps holds how many steps each call took.
	steps []int
	log   string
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
	accepted := make([]int, len(runs[0].steps))
	checkpoints := 0
	var all strings.Builder
	for _, r := range runs {
		for i, n := range r.steps {
			if n > 0 {
				accepted[i]++
			}
		}
		checkpoints += len(r.order) - len(r.steps)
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
	case slices.Max(accepted) == 0:
		return "", errors.New("explore: the code refused every call in every order, so nothing was checked")
	case checkpoints == 0:
		return "", errors.New("explore: no call reached a checkpoint, so each ran as a whole and no race could show. Call Checkpoint where another goroutine may come in between")
	}
	summary := fmt.Sprintf("orders of %d calls that follow the model: %d", len(accepted), len(runs))
	switch {
	case opts.Sample > 0:
		summary += fmt.Sprintf(", from %d random draws, not all that are possible", opts.Sample)
	case opts.Only != "":
		summary += ", because Only is set. The others were not tried"
	}
	refused := 0
	for i, n := range accepted {
		refused += len(runs) - n
		if n == 0 {
			summary += fmt.Sprintf("; the code refused %s in every order", who(runs[0].names, i))
		}
	}
	if refused > 0 {
		summary += fmt.Sprintf("; the code refused %d of %d calls, and whether the model allows them was not checked", refused, len(runs)*len(accepted))
	}
	return summary, nil
}

// describeFailure shows the failing order with the fewest switches between
// calls, which is the easiest to follow, and names some of the others.
func describeFailure(runs []orderRun, failed []string, logs map[string]string, verify func(string) (string, []string, error)) error {
	best, fewest := orderRun{}, 0
	var others []string
	fails := map[string]bool{}
	for _, name := range failed {
		fails[name] = true
	}
	for _, r := range runs {
		name := token(r.order)
		if !fails[name] {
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
	fmt.Fprintf(&b, "explore: %d of %d orders fail.\n", len(failed), len(runs))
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

const mustRepeat = "The code must do the same each time, so it cannot depend on clocks, random numbers or goroutines of its own"

// sameLog compares logs without the order of their lists: a set may have been
// written in the order that a map gave.
func sameLog(a, b string) bool {
	var sorted func(v any) any
	sorted = func(v any) any {
		switch v := v.(type) {
		case map[string]any:
			for name, value := range v {
				v[name] = sorted(value)
			}
		case []any:
			for i, value := range v {
				v[i] = sorted(value)
			}
			slices.SortFunc(v, func(a, b any) int { return bytes.Compare(marshal(a), marshal(b)) })
		}
		return v
	}
	read := func(log string) (events []string) {
		for _, line := range strings.Split(log, "\n") {
			var e any
			_ = json.Unmarshal([]byte(line), &e) // The last line is empty.
			events = append(events, string(marshal(sorted(e))))
		}
		return events
	}
	return a == b || slices.Equal(read(a), read(b))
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
		seen := map[string]string{}
		for i := 0; i < opts.Sample; i++ {
			r, err := runOrder(newSystem, opts, func(_ int, live []int) (int, error) {
				return live[draw.Intn(len(live))], nil
			})
			if err != nil {
				return runs, false, err
			}
			name := token(r.order)
			log, again := seen[name]
			switch {
			case !again:
				seen[name] = r.log
				runs = append(runs, r)
			case !sameLog(log, r.log):
				return runs, false, fmt.Errorf("the order %s gave other events the second time. %s", name, mustRepeat)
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
				return 0, errors.New("the same order of calls did not end or stop at the same places twice. " + mustRepeat)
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

const notAlone = "is not alone: a goroutine that the code started reached a checkpoint. Only the goroutine of the call itself may, and it must wait for those that it starts"

// maxCheckpoints is how many a call may reach. One that waits for another in
// a loop would reach them for ever.
const maxCheckpoints = 100

// The phases of a run in which no call is running.
const (
	before = -1
	after  = -2
)

// A conductor lets one call run at a time.
type conductor struct {
	mu sync.Mutex
	// running is the call that was let on last, or before or after.
	running int
	// stray is set when a goroutine that is not ours reached a checkpoint.
	stray bool
	// reader is the goroutine that reads State, and goroutines holds the one
	// of each call.
	reader     string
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

// checkpoint stops the call that is running. The number that the code gives
// is not needed: no other call can be here.
//
// When the order is given up, the calls that are stopped stay so for ever.
// Ending their goroutines would run their deferred functions, and unlocking a
// mutex that is not locked ends the whole test program.
func (c *conductor) checkpoint(int) {
	me := goroutine()
	c.mu.Lock()
	call := c.running
	stray := call >= 0 && me != c.goroutines[call] || call == after && me != c.reader
	c.stray = c.stray || stray
	c.mu.Unlock()
	if call < 0 {
		return
	}
	c.tell(signal{})
	if stray {
		select {}
	}
	<-c.gates[call]
}

// enter begins a phase, and tells whether another goroutine reached a
// checkpoint until now.
func (c *conductor) enter(running int) (stray bool) {
	c.mu.Lock()
	defer c.mu.Unlock()
	c.running = running
	return c.stray
}

// let lets a call run up to its next checkpoint or its end.
func (c *conductor) let(call int, timeout time.Duration) signal {
	c.enter(call)
	c.gates[call] <- struct{}{}
	timer := time.NewTimer(timeout)
	defer timer.Stop()
	select {
	case s := <-c.signals:
		if c.enter(call) {
			s.problem = notAlone
		}
		return s
	case <-timer.C:
		return signal{problem: fmt.Sprintf("did not go on within %v. It may wait for a lock that another call holds at a checkpoint (move that checkpoint out of the lock), for a lock that a call never released, or for something else that another call does, which cannot be explored. If it is only slow, raise Timeout", timeout)}
	}
}

// start prepares the goroutine of a call, which waits to be let on.
func (c *conductor) start(i int, run func() int) {
	go func() {
		c.mu.Lock()
		c.goroutines[i] = goroutine()
		c.mu.Unlock()
		<-c.gates[i]
		guard(run, c.tell)
	}()
}

// guard runs code of the user and tells how it ended.
func guard(run func() int, tell func(signal)) {
	end := signal{problem: "ended its goroutine"}
	defer func() {
		if cause := recover(); cause != nil {
			end.problem = fmt.Sprintf("panicked: %v\n%s", cause, debug.Stack())
		}
		tell(end)
	}()
	n := run()
	end = signal{done: true, steps: n}
}

// read calls State, which may wait for a lock that a call never released.
func (c *conductor) read(state func() map[string]any, timeout time.Duration) (map[string]any, error) {
	// Only the goroutine touches values until it has ended: it may go on after
	// the timeout.
	var values map[string]any
	ended := make(chan signal, 1)
	go func() {
		c.mu.Lock()
		c.reader = goroutine()
		c.mu.Unlock()
		guard(func() int { values = state(); return 0 }, func(s signal) { ended <- s })
	}()
	timer := time.NewTimer(timeout)
	defer timer.Stop()
	select {
	case s := <-ended:
		if s.problem != "" {
			return nil, fmt.Errorf("State %s", s.problem)
		}
	case <-timer.C:
		return nil, fmt.Errorf("State did not return within %v. It may wait for a lock that a call never released. If it is only slow, raise Timeout", timeout)
	}
	if len(values) == 0 {
		return nil, errors.New("State returned no variables. Without the values, a lost update would look right")
	}
	return values, nil
}

// runOrder makes a new system and runs its calls, one at a time. choose picks
// the call to let on among those that are live, from the lowest number.
func runOrder(newSystem func(*Tracer) System, opts ExploreOptions, choose func(at int, live []int) (int, error)) (r orderRun, err error) {
	log := &tally{}
	tracer := NewTracer(log)
	c := &conductor{
		running: before,
		signals: make(chan signal),
		stop:    make(chan struct{}),
	}
	defer close(c.stop)
	// Set first, for tracers that the system makes with WithRun.
	tracer.checkpoint = c.checkpoint
	system := newSystem(tracer)
	if len(system.Calls) < 2 {
		return r, errors.New("the system needs two Calls or more: a call on its own has no race")
	}
	if system.State == nil {
		return r, errors.New("the system has no State. Without the values, a lost update would look right")
	}
	boundary := func(e *Event) error {
		state, err := c.read(system.State, opts.Timeout)
		if err != nil {
			return err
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

	var live []int
	for i, call := range system.Calls {
		live = append(live, i)
		r.names = append(r.names, call.Name)
		c.gates = append(c.gates, make(chan struct{}))
	}
	c.goroutines = make([]string, len(system.Calls))
	for i, call := range system.Calls {
		c.start(i, call.Run)
	}

	logged := make([]int, len(system.Calls))
	checkpoints := make([]int, len(system.Calls))
	r.steps = make([]int, len(system.Calls))
	for len(live) > 0 {
		call, err := choose(len(r.order), slices.Clone(live))
		if err != nil {
			return r, err
		}
		r.live = append(r.live, slices.Clone(live))
		r.order = append(r.order, call)
		wrong := func(format string, args ...any) error {
			return fmt.Errorf("in the order %s, %s %s", token(r.order), who(r.names, call), fmt.Sprintf(format, args...))
		}
		got := c.let(call, opts.Timeout)
		logged[call] += log.take()
		if got.problem != "" {
			return r, wrong("%s", got.problem)
		}
		if !got.done {
			if checkpoints[call]++; checkpoints[call] > maxCheckpoints {
				return r, fmt.Errorf("%s reached more than %d checkpoints. If it waits for another call in a loop, it cannot be explored", who(r.names, call), maxCheckpoints)
			}
			continue
		}
		live = slices.DeleteFunc(live, func(c int) bool { return c == call })
		r.steps[call] = got.steps
		if logged[call] != got.steps {
			return r, wrong("took %s, but it logged %d", steps(got.steps), logged[call])
		}
	}
	c.enter(after)
	if err := boundary(tracer.End()); err != nil {
		return r, fmt.Errorf("in the order %s, %w", token(r.order), err)
	}
	switch {
	case c.enter(after):
		return r, fmt.Errorf("in the order %s, a goroutine that the code started reached a checkpoint after the calls had returned. A call must wait for the goroutines that it starts", token(r.order))
	case log.take() != 1:
		return r, fmt.Errorf("in the order %s, an event was logged after the calls had returned. A call must log its steps before it returns, and State must log none", token(r.order))
	}
	r.log, err = named(log.Events(), token(r.order))
	return r, err
}

// who names a call in a message.
func who(names []string, call int) string {
	if name := names[call]; name != "" {
		return fmt.Sprintf("call %d (%s)", call+1, name)
	}
	return fmt.Sprintf("call %d", call+1)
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
		if e["run"] != nil {
			return "", errors.New("an event has a `run` of its own. Log with the tracer that Explore gives, not with one from WithRun")
		}
		e["run"] = marshal(run)
		b.Write(record(marshal(e)))
	}
	return b.String(), nil
}

var failedRun = regexp.MustCompile(`(?m)^  (✗|\?) run "([0-9,]+)" `)

// verifyRuns checks a log with the qedo command. It returns the text of the
// result and the names of the runs that fail. Runs that could not be checked
// (?) are named only if no run is wrong (✗).
func verifyRuns(file, model, log string) (text string, failed []string, err error) {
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
	// The file is gone when the text is read.
	readable := func(text string) string { return strings.ReplaceAll(text, path, "the log") }
	// go test repeats an old pass until a file changes that this process has
	// opened. A model that is missing is reported by the command.
	if f, err := os.Open(file); err == nil {
		f.Close()
	}
	var unknown []string
	var mistakes strings.Builder
	args := []string{"verify", "--complete", file, path}
	if model != "" {
		args = append(args, "--model", model)
	}
	cmd := exec.Command(command, args...)
	cmd.Stderr = &mistakes
	out, err := cmd.Output()
	for _, m := range failedRun.FindAllStringSubmatch(string(out), -1) {
		if m[1] == "✗" {
			failed = append(failed, m[2])
		} else {
			unknown = append(unknown, m[2])
		}
	}
	if len(failed) == 0 {
		failed = unknown
	}
	var exit *exec.ExitError
	switch {
	case err == nil && len(failed) == 0:
		return string(out), nil, nil
	case errors.As(err, &exit) && exit.ExitCode() == 1 && len(failed) > 0:
		return readable(string(out)), failed, nil
	}
	return "", nil, fmt.Errorf("%s verify could not check the runs (%v): %s", command, err, readable(string(out)+mistakes.String()))
}
