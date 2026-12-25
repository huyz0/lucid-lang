package cases

import (
	"sync"
	"testing"

	qedo "github.com/huyz0/qedo/libs/go"
)

// A Kitchen knows about one order.
type Kitchen struct {
	lock  sync.Mutex
	order string
	diary *qedo.Tracer
}

func (k *Kitchen) OrderArrives() {
	k.diary.Checkpoint(1) // The others may come in here.
	k.lock.Lock()
	defer k.lock.Unlock()
	if k.order == "Unknown" {
		k.order = "Waiting"
	}
	k.log("order_arrives")
}

func (k *Kitchen) CancelArrives() {
	k.diary.Checkpoint(2)
	k.lock.Lock()
	defer k.lock.Unlock()
	if k.order != "InOven" {
		k.order = "Cancelled"
	}
	k.log("cancel_arrives")
}

func (k *Kitchen) Bake() bool {
	k.diary.Checkpoint(3)
	k.lock.Lock()
	defer k.lock.Unlock()
	if k.order != "Waiting" {
		return false
	}
	k.order = "InOven"
	k.log("bake")
	return true
}

func (k *Kitchen) log(step string) {
	k.diary.Step(step).Set("order", k.order).Emit()
}

func TestPizzaOrder(t *testing.T) {
	qedo.Explore(t, "pizza-order.qed", func(diary *qedo.Tracer) qedo.System {
		kitchen := &Kitchen{order: "Unknown", diary: diary}
		return qedo.System{
			Calls: []qedo.Call{
				qedo.OneStep("Order", func() bool { kitchen.OrderArrives(); return true }),
				qedo.OneStep("Cancel", func() bool { kitchen.CancelArrives(); return true }),
				qedo.OneStep("Cook", kitchen.Bake),
			},
			State: func() map[string]any { return map[string]any{"order": kitchen.order} },
		}
	}, qedo.ExploreOptions{})
}
