package cases

import (
	"slices"
	"sync"
	"testing"

	qedo "github.com/huyz0/qedo/libs/go"
)

// A Theatre has one seat, and a bank that can hold money.
type Theatre struct {
	lock       sync.Mutex
	seat       int // 0: nobody has it.
	sold       bool
	held, paid []int
	diary      *qedo.Tracer
}

// Buy returns whether the guest got the seat. They may still lose it again.
func (t *Theatre) Buy(guest int) bool {
	t.diary.Checkpoint(guest) // The others may come in here.
	if !t.takeSeat(guest) {
		return false
	}
	t.diary.Checkpoint(guest) // And here, on the way to the bank.
	t.holdMoney(guest)
	t.diary.Checkpoint(guest) // And here, on the way back.
	t.finish(guest)
	return true
}

func (t *Theatre) takeSeat(guest int) bool {
	t.lock.Lock()
	defer t.lock.Unlock()
	if t.seat != 0 {
		return false
	}
	t.seat = guest
	t.log(t.diary.Step("take_seat").Actor("Guest", guest))
	return true
}

func (t *Theatre) holdMoney(guest int) {
	t.lock.Lock()
	defer t.lock.Unlock()
	t.held = append(t.held, guest)
	t.log(t.diary.Step("hold_money").Actor("Guest", guest))
}

func (t *Theatre) finish(guest int) {
	t.lock.Lock()
	defer t.lock.Unlock()
	mine := t.seat == guest
	if mine {
		t.sold = true
	}
	t.log(t.diary.Step("sell").Actor("Guest", guest))

	// Nobody can take a sold seat, so what we know stays true.
	t.held = slices.DeleteFunc(t.held, func(other int) bool { return other == guest })
	if mine {
		t.paid = append(t.paid, guest)
	}
	t.log(t.diary.Step("settle").Actor("Guest", guest))
}

func (t *Theatre) TimeIsUp() bool {
	t.diary.Checkpoint(3)
	t.lock.Lock()
	defer t.lock.Unlock()
	if t.seat == 0 || t.sold {
		return false
	}
	t.seat = 0
	t.log(t.diary.Step("time_is_up"))
	return true
}

func (t *Theatre) state() map[string]any {
	return map[string]any{"seat": t.seat, "sold": t.sold, "held": t.held, "paid": t.paid}
}

func (t *Theatre) log(entry *qedo.Event) {
	for name, value := range t.state() {
		entry.Set(name, value)
	}
	entry.Emit()
}

func TestOneSeat(t *testing.T) {
	qedo.Explore(t, "one-seat.qed", func(diary *qedo.Tracer) qedo.System {
		theatre := &Theatre{held: []int{}, paid: []int{}, diary: diary}
		buy := func(guest int) func() int {
			return func() int {
				if theatre.Buy(guest) {
					return 4
				}
				return 0
			}
		}
		return qedo.System{
			Calls: []qedo.Call{
				{Name: "Guest 1", Run: buy(1)},
				{Name: "Guest 2", Run: buy(2)},
				qedo.OneStep("Clock", theatre.TimeIsUp),
			},
			State: theatre.state,
		}
	}, qedo.ExploreOptions{})
}
