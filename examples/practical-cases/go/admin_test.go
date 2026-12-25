package cases

import (
	"slices"
	"sync"
	"testing"

	qedo "github.com/huyz0/qedo/libs/go"
)

type Team struct {
	lock   sync.Mutex
	admins []int
	diary  *qedo.Tracer
}

// Leave lets an admin leave, but never the last one.
func (t *Team) Leave(admin int) bool {
	t.diary.Checkpoint(admin) // The other one may come in here.
	t.lock.Lock()
	defer t.lock.Unlock()
	enough := len(t.admins) > 1
	if !enough {
		return false
	}
	t.admins = slices.DeleteFunc(t.admins, func(other int) bool { return other == admin })
	t.diary.Step("leave").Actor("Admin", admin).Set("admins", t.admins).Emit()
	return true
}

func TestLastAdmin(t *testing.T) {
	qedo.Explore(t, "last-admin.qed", func(diary *qedo.Tracer) qedo.System {
		team := &Team{admins: []int{1, 2}, diary: diary}
		return qedo.System{
			Calls: []qedo.Call{
				qedo.OneStep("Admin 1", func() bool { return team.Leave(1) }),
				qedo.OneStep("Admin 2", func() bool { return team.Leave(2) }),
			},
			State: func() map[string]any { return map[string]any{"admins": team.admins} },
		}
	}, qedo.ExploreOptions{})
}
