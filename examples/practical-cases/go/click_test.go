package cases

import (
	"sync"
	"testing"

	qedo "github.com/huyz0/qedo/libs/go"
)

type Bank struct {
	lock    sync.Mutex
	paid    bool
	charged int
	diary   *qedo.Tracer
}

// Pay takes the money for the robot, but only once.
func (b *Bank) Pay(click int) bool {
	b.diary.Checkpoint(click) // Another click may come in here.
	b.lock.Lock()
	defer b.lock.Unlock()
	seen := b.paid
	if !seen {
		b.paid = true
		b.charged++
	}
	b.diary.Step("pay").Actor("Click", click).Set("paid", b.paid).Set("charged", b.charged).Emit()
	return true
}

func TestDoubleClick(t *testing.T) {
	qedo.Explore(t, "double-click.qed", func(diary *qedo.Tracer) qedo.System {
		bank := &Bank{diary: diary}
		return qedo.System{
			Calls: []qedo.Call{
				qedo.OneStep("Click 1", func() bool { return bank.Pay(1) }),
				qedo.OneStep("Click 2", func() bool { return bank.Pay(2) }),
			},
			State: func() map[string]any {
				return map[string]any{"paid": bank.paid, "charged": bank.charged}
			},
		}
	}, qedo.ExploreOptions{})
}
