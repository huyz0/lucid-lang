package lucid

import (
	"fmt"
	"strconv"
	"strings"
	"time"
)

// Replay makes a fresh shared implementation and drives one call per actor
// through a token from lucid schedules. A positive signal is a checkpoint,
// a negative signal is completion. Only one actor is released at a time.
func Replay(token string, makeAction func(*Tracer) func(int) bool) (string, error) {
	parts := strings.Split(token, ",")
	if len(parts) > 256 {
		return "", fmt.Errorf("schedule too long")
	}
	ids := make([]int, len(parts))
	remaining := make([]int, len(parts)+1)
	n := 0
	for i, word := range parts {
		id, err := strconv.Atoi(word)
		if err != nil || strconv.Itoa(id) != word || id < 1 || id > len(parts) {
			return "", fmt.Errorf("invalid schedule %q", token)
		}
		ids[i] = id
		remaining[id]++
		n = max(n, id)
	}
	gates := make([]chan struct{}, n+1)
	for i := 1; i <= n; i++ {
		if remaining[i] == 0 {
			return "", fmt.Errorf("missing actor %d", i)
		}
		gates[i] = make(chan struct{}, 1)
	}
	type event struct {
		id  int
		err any
	}
	signals := make(chan event, n+1)
	cancel := make(chan struct{})
	defer close(cancel)
	log := &Memory{}
	tracer := NewTracer(log).WithRun(token)
	tracer.checkpoint = func(id int) {
		if id < 1 || id > n {
			panic("invalid checkpoint ID")
		}
		signals <- event{id, nil}
		select {
		case <-gates[id]:
		case <-cancel:
			panic("schedule stopped")
		}
	}
	action := makeAction(tracer)
	for id := 1; id <= n; id++ {
		go func() {
			defer func() {
				if failure := recover(); failure != nil {
					signals <- event{0, failure}
				}
			}()
			select {
			case <-gates[id]:
			case <-cancel:
				return
			}
			if !action(id) {
				signals <- event{0, "action refused"}
				return
			}
			signals <- event{-id, nil}
		}()
	}
	for _, id := range ids {
		gates[id] <- struct{}{}
		remaining[id]--
		expected := id
		if remaining[id] == 0 {
			expected = -id
		}
		select {
		case got := <-signals:
			if got.id != expected {
				return "", fmt.Errorf("schedule %s diverged: expected %d, got %d (%v)", token, expected, got.id, got.err)
			}
		case <-time.After(10 * time.Second):
			return "", fmt.Errorf("schedule %s timed out at actor %d", token, id)
		}
	}
	return log.Lines(), nil
}
