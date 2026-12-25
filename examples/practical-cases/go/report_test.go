package cases

import (
	"sync"
	"testing"

	qedo "github.com/huyz0/qedo/libs/go"
)

// A Database has the lock, and the report with the turn that wrote it.
type Database struct {
	lock         sync.Mutex // Makes each step one step, like a transaction.
	turn, report int
	free         bool
	diary        *qedo.Tracer
}

// Work is what one server does: it takes its turn, and writes the report.
func (d *Database) Work(server int) int {
	d.diary.Checkpoint(server) // The others may come in here.
	mine := d.takeLock(server)
	if mine == 0 {
		return 0
	}
	d.diary.Checkpoint(server) // And here, while the server is slow.
	d.write(server, mine)
	return 2
}

func (d *Database) takeLock(server int) int {
	d.lock.Lock()
	defer d.lock.Unlock()
	if !d.free {
		return 0
	}
	d.free = false
	d.turn++
	d.log(d.diary.Step("take_lock").Actor("Server", server))
	return d.turn
}

func (d *Database) write(server, mine int) {
	d.lock.Lock()
	defer d.lock.Unlock()
	if mine >= d.report {
		d.report = mine
	}
	if mine == d.turn {
		d.free = true
	}
	d.log(d.diary.Step("write").Actor("Server", server))
}

func (d *Database) TimeIsUp() bool {
	d.diary.Checkpoint(3)
	d.lock.Lock()
	defer d.lock.Unlock()
	if d.free {
		return false
	}
	d.free = true
	d.log(d.diary.Step("time_is_up"))
	return true
}

func (d *Database) log(entry *qedo.Event) {
	entry.Set("turn", d.turn).Set("free", d.free).Set("report", d.report).Emit()
}

func TestDayReport(t *testing.T) {
	qedo.Explore(t, "day-report.qed", func(diary *qedo.Tracer) qedo.System {
		database := &Database{free: true, diary: diary}
		return qedo.System{
			Calls: []qedo.Call{
				{Name: "Server 1", Run: func() int { return database.Work(1) }},
				{Name: "Server 2", Run: func() int { return database.Work(2) }},
				qedo.OneStep("Clock", database.TimeIsUp),
			},
			State: func() map[string]any {
				return map[string]any{
					"turn": database.turn, "free": database.free, "report": database.report,
				}
			},
		}
	}, qedo.ExploreOptions{})
}
