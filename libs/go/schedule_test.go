package lucid

import (
	"reflect"
	"strings"
	"testing"
)

func TestReplay(t *testing.T) {
	var seen []int
	log, err := Replay("2,1,1,2,1,2", func(tr *Tracer) func(int) bool {
		return func(id int) bool {
			for i := 0; i < 2; i++ {
				seen = append(seen, id)
				tr.Checkpoint(id)
			}
			seen = append(seen, id)
			tr.Step("commit").Actor("Worker", id).Emit()
			return true
		}
	})
	if err != nil || !reflect.DeepEqual(seen, []int{2, 1, 1, 2, 1, 2}) || strings.Count(log, `"run":"2,1,1,2,1,2"`) != 2 {
		t.Fatal(seen, log, err)
	}
	NewTracer(&Memory{}).Checkpoint(1)
}

func TestReplayFailure(t *testing.T) {
	immediate := func(*Tracer) func(int) bool { return func(int) bool { return true } }
	for _, token := range []string{"", "2", "1,0", "2,2", "1,1", "invalid", strings.Repeat("1,", 256) + "1"} {
		if _, err := Replay(token, immediate); err == nil {
			t.Fatal(token)
		}
	}
	for _, action := range []func(*Tracer) func(int) bool{
		func(tr *Tracer) func(int) bool { return func(int) bool { tr.Checkpoint(-1); return true } },
		func(*Tracer) func(int) bool { return func(int) bool { return false } },
		func(*Tracer) func(int) bool { return func(int) bool { panic("failure") } },
		func(tr *Tracer) func(int) bool { return func(id int) bool { tr.Checkpoint(id); return true } },
	} {
		if _, err := Replay("1", action); err == nil {
			t.Fatal("expected divergence")
		}
	}
}
