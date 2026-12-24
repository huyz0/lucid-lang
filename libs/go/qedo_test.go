package qedo

import (
	"bytes"
	"encoding/json"
	"errors"
	"log/slog"
	"strings"
	"testing"
)

func TestEvents(t *testing.T) {
	log := &Memory{}
	tr := NewTracer(log).WithRun("r1")
	tr.Init().Set("x", 0).Emit()
	tr.Step("go").Single("Server").Set("x", 1).Set("x", 2).Emit()
	tr.Step("transfer").Actor("Teller", 1).Emit()
	tr.Step("on Ping").Actor("Node", "ana").Set("seen", SetOf(2, 1)).Set("m", map[int]bool{1: true}).Set("bad", func() {}).Emit()
	tr.Step("zero").Actor("Slot", 0).Emit()
	tr.End().Set("x", 2).Emit()
	want := `{"qedo":{"init":true,"state":{"x":0},"run":"r1","seq":0}}
{"qedo":{"step":"go","actor":"Server","state":{"x":2},"run":"r1","seq":1}}
{"qedo":{"step":"transfer","actor":"Teller","id":1,"run":"r1","seq":2}}
{"qedo":{"step":"on Ping","actor":"Node","id":"ana","state":{"bad":null,"m":{"1":true},"seen":[1,2]},"run":"r1","seq":3}}
{"qedo":{"step":"zero","actor":"Slot","id":0,"run":"r1","seq":4}}
{"qedo":{"end":true,"state":{"x":2},"run":"r1","seq":5}}
`
	if got := log.Lines(); got != want {
		t.Fatalf("got\n%s\nwant\n%s", got, want)
	}
	if n := len(log.Events()); n != 6 {
		t.Fatalf("%d events", n)
	}
	if got := string(NewTracer(log).Step("a").JSON()); got != `{"step":"a","seq":0}` {
		t.Fatal(got)
	}
}

func TestSinks(t *testing.T) {
	var buf bytes.Buffer
	NewTracer(NewJSONLines(&buf)).Step("a").Emit()
	if buf.String() != `{"qedo":{"step":"a","seq":0}}`+"\n" {
		t.Fatal(buf.String())
	}
	var got []string
	NewTracer(SinkFunc(func(e json.RawMessage) { got = append(got, string(e)) })).Step("b").Emit()
	if len(got) != 1 || got[0] != `{"step":"b","seq":0}` {
		t.Fatal(got)
	}
	var out bytes.Buffer
	logger := slog.New(slog.NewJSONHandler(&out, &slog.HandlerOptions{ReplaceAttr: func(_ []string, a slog.Attr) slog.Attr {
		if a.Key == slog.TimeKey {
			return slog.Attr{}
		}
		return a
	}}))
	NewTracer(SlogSink{Logger: logger}).Step("c").Set("x", 1).Emit()
	if out.String() != `{"level":"INFO","msg":"qedo step","qedo":{"step":"c","state":{"x":1},"seq":0}}`+"\n" {
		t.Fatal(out.String())
	}
}

type failingWriter struct{}

func (failingWriter) Write([]byte) (int, error) { return 0, errors.New("disk full") }

func TestWriteErrorsAreIgnored(t *testing.T) {
	NewTracer(NewJSONLines(failingWriter{})).Step("a").Emit()
}

func TestSets(t *testing.T) {
	b, err := json.Marshal(SetOf("b", "a"))
	if err != nil || string(b) != `["a","b"]` {
		t.Fatal(string(b), err)
	}
	b, _ = json.Marshal(SetOf[int]())
	if string(b) != `[]` {
		t.Fatal(string(b))
	}
	if !strings.Contains(string(marshal(make(chan int))), "null") {
		t.Fatal("unmarshalable values become null")
	}
}
