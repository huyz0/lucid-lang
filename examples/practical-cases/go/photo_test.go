package cases

import (
	"sync"
	"testing"

	qedo "github.com/huyz0/qedo/libs/go"
)

// An Album has a main database and its copy. Photo 0 is the old one, and 1 is
// the new one.
type Album struct {
	lock              sync.Mutex
	main, copy, shown int
	diary             *qedo.Tracer
}

// Visit is what Zoe does: she saves her new photo, and loads the page twice.
func (a *Album) Visit() int {
	a.diary.Checkpoint(1) // The copy may catch up here.
	saved := a.save()
	for range 2 {
		a.diary.Checkpoint(1) // And here.
		a.look(saved)
	}
	return 3
}

func (a *Album) save() int {
	a.lock.Lock()
	defer a.lock.Unlock()
	a.main = 1
	a.log(a.diary.Step("save").Single("Zoe"))
	return a.main
}

// look reads from the copy if it is new enough.
func (a *Album) look(saved int) {
	a.lock.Lock()
	defer a.lock.Unlock()
	if a.copy >= saved {
		a.shown = a.copy
	} else {
		a.shown = a.main
	}
	a.log(a.diary.Step("look").Single("Zoe"))
}

// CatchUp gives the copy what is in the main database.
func (a *Album) CatchUp() {
	a.diary.Checkpoint(2)
	a.lock.Lock()
	defer a.lock.Unlock()
	a.copy = a.main
	a.log(a.diary.Step("catch_up"))
}

func (a *Album) log(entry *qedo.Event) {
	entry.Set("main", a.main).Set("copy", a.copy).Set("shown", a.shown).Emit()
}

func TestNewPhoto(t *testing.T) {
	qedo.Explore(t, "photo-copy.qed", func(diary *qedo.Tracer) qedo.System {
		album := &Album{diary: diary}
		return qedo.System{
			Calls: []qedo.Call{
				{Name: "Zoe", Run: album.Visit},
				qedo.OneStep("Copy", func() bool { album.CatchUp(); return true }),
			},
			State: func() map[string]any {
				return map[string]any{"main": album.main, "copy": album.copy, "shown": album.shown}
			},
		}
	}, qedo.ExploreOptions{})
}
