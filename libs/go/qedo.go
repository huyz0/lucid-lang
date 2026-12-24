// Package qedo checks real Go code against a Qedo model
// (https://github.com/huyz0/qedo).
//
//   - Trace checking: call [Tracer.Step] where the code takes a step the
//     model describes. Events go to your logger (log/slog through
//     [SlogSink]); `qedo verify model.qed app.log` checks every logged run
//     against the model.
//   - Generated tests: `qedo tests model.qed -o tests.json` writes test
//     cases; [Run] or [ForEach] drive your code through them with an
//     [Adapter] and report the first difference in each.
//
// The event format is §8.5 of the Qedo spec.
package qedo

import (
	"bytes"
	"context"
	"encoding/json"
	"io"
	"log/slog"
	"sort"
	"sync"
	"sync/atomic"
)

// A Sink receives step events: the JSON object stored under "qedo".
type Sink interface {
	Emit(event json.RawMessage)
}

// SinkFunc makes a function a [Sink], for example one that adds an
// OpenTelemetry span event with the attribute "qedo" set to string(event).
type SinkFunc func(event json.RawMessage)

func (f SinkFunc) Emit(event json.RawMessage) { f(event) }

// JSONLines writes one {"qedo": …} record per line to a writer.
type JSONLines struct {
	mu sync.Mutex
	w  io.Writer
}

func NewJSONLines(w io.Writer) *JSONLines { return &JSONLines{w: w} }

func (j *JSONLines) Emit(event json.RawMessage) {
	j.mu.Lock()
	defer j.mu.Unlock()
	// A failed write must not stop the program being traced.
	_, _ = j.w.Write(record(event))
}

func record(event json.RawMessage) []byte {
	var b bytes.Buffer
	b.WriteString(`{"qedo":`)
	b.Write(event)
	b.WriteString("}\n")
	return b.Bytes()
}

// Memory keeps events in memory, for tests.
type Memory struct {
	mu     sync.Mutex
	events []json.RawMessage
}

func (m *Memory) Emit(event json.RawMessage) {
	m.mu.Lock()
	defer m.mu.Unlock()
	m.events = append(m.events, event)
}

// Events returns the events written so far.
func (m *Memory) Events() []json.RawMessage {
	m.mu.Lock()
	defer m.mu.Unlock()
	return append([]json.RawMessage(nil), m.events...)
}

// Lines returns the events as a log that `qedo verify` reads.
func (m *Memory) Lines() string {
	var b bytes.Buffer
	for _, e := range m.Events() {
		b.Write(record(e))
	}
	return b.String()
}

// SlogSink writes events through log/slog at level Info with the message
// "qedo step" and the attribute "qedo". Use a [slog.JSONHandler] so the log
// lines are JSON that `qedo verify` reads.
type SlogSink struct {
	Logger *slog.Logger
}

func (s SlogSink) Emit(event json.RawMessage) {
	s.Logger.LogAttrs(context.Background(), slog.LevelInfo, "qedo step", slog.Any("qedo", event))
}

// A Tracer writes step events. It is safe to use from many goroutines.
type Tracer struct {
	checkpoint func(int)
	sink       Sink
	run        string
	seq        atomic.Uint64
}

// NewTracer returns a tracer writing to sink.
func NewTracer(sink Sink) *Tracer { return &Tracer{sink: sink} }

// WithRun returns a tracer that marks every event with a run name, so one
// log can hold several runs. It shares the sink but counts on its own: make
// one per run and share it.
func (t *Tracer) WithRun(run string) *Tracer {
	return &Tracer{sink: t.sink, run: run, checkpoint: t.checkpoint}
}

// Checkpoint lets another call come in between under [Explore] and [Replay].
// With other tracers it does nothing. Replay needs the number of the call as
// id. Explore ignores it, so any number will do.
func (t *Tracer) Checkpoint(id int) {
	if t.checkpoint != nil {
		t.checkpoint(id)
	}
}

// Step starts an event for step name: an action, a process step's label or a
// message handler ("on Reply"). Emit it while still holding any lock that
// protects the state it reports, so events come out in step order.
func (t *Tracer) Step(name string) *Event { return &Event{t: t, ev: event{Step: name}} }

// Init starts an event giving the initial state.
func (t *Tracer) Init() *Event { return &Event{t: t, ev: event{Init: true}} }

// End starts an event giving the final state. Emit it once all goroutines of
// the run are done.
func (t *Tracer) End() *Event { return &Event{t: t, ev: event{End: true}} }

type event struct {
	Init  bool            `json:"init,omitempty"`
	End   bool            `json:"end,omitempty"`
	Step  string          `json:"step,omitempty"`
	Actor string          `json:"actor,omitempty"`
	ID    json.RawMessage `json:"id,omitempty"`
	State map[string]any  `json:"state,omitempty"`
	Run   string          `json:"run,omitempty"`
	Seq   uint64          `json:"seq"`
}

// An Event is a step event being built; [Event.Emit] writes it.
type Event struct {
	t  *Tracer
	ev event
}

// Actor names the copy taking the step: Actor("Teller", 1) is Teller[1]. The
// id is the copy's number, or its key for `actor A in S`.
func (e *Event) Actor(name string, id any) *Event {
	e.ev.Actor = name
	e.ev.ID = marshal(id)
	return e
}

// Single names a single actor (declared without `count` or `in`).
func (e *Event) Single(name string) *Event {
	e.ev.Actor = name
	return e
}

// Set records a variable's value right after the step, by its model name
// (alice, Transfer[1].a, or a for the acting copy's own variable).
func (e *Event) Set(name string, value any) *Event {
	if e.ev.State == nil {
		e.ev.State = map[string]any{}
	}
	e.ev.State[name] = json.RawMessage(marshal(value))
	return e
}

// JSON returns the event without writing it. It takes the next seq, so qedo
// verify sees a number left out unless you write it yourself.
func (e *Event) JSON() json.RawMessage {
	e.ev.Run = e.t.run
	e.ev.Seq = e.t.seq.Add(1) - 1
	return marshal(e.ev)
}

// Emit writes the event.
func (e *Event) Emit() { e.t.sink.Emit(e.JSON()) }

// Values that cannot be written as JSON become null, which the checker
// reports clearly.
func marshal(v any) json.RawMessage {
	b, err := json.Marshal(v)
	if err != nil {
		return json.RawMessage("null")
	}
	return b
}

// Set is a set of values, written as a sorted JSON array. Go has no set type;
// use Set for model variables of type `set of T`.
type Set[T comparable] map[T]struct{}

// SetOf returns a set holding the values.
func SetOf[T comparable](values ...T) Set[T] {
	s := Set[T]{}
	for _, v := range values {
		s[v] = struct{}{}
	}
	return s
}

func (s Set[T]) MarshalJSON() ([]byte, error) {
	texts := make([]string, 0, len(s))
	for v := range s {
		texts = append(texts, string(marshal(v)))
	}
	sort.Strings(texts)
	items := make([]json.RawMessage, len(texts))
	for i, t := range texts {
		items[i] = json.RawMessage(t)
	}
	return json.Marshal(items)
}
