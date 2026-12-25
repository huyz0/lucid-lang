package cases

import (
	"sync"
	"testing"

	qedo "github.com/huyz0/qedo/libs/go"
)

// The text of a Page is only a number here: how many changes are in it.
type Page struct {
	lock             sync.Mutex
	changes, version int
	diary            *qedo.Tracer
}

// Edit opens the page, changes the text, and saves it.
func (p *Page) Edit(writer int) int {
	p.diary.Checkpoint(writer) // The other one may come in here.
	p.lock.Lock()
	text, seen := p.changes, p.version
	p.log("open", writer)
	p.lock.Unlock()
	p.diary.Checkpoint(writer) // And here.
	if !p.save(writer, text+1, seen) {
		return 1
	}
	return 2
}

func (p *Page) save(writer, text, seen int) bool {
	p.lock.Lock()
	defer p.lock.Unlock()
	if seen != p.version {
		return false
	}
	p.changes = text
	p.version++
	p.log("save", writer)
	return true
}

func (p *Page) log(step string, writer int) {
	entry := p.diary.Step(step).Actor("Writer", writer)
	entry.Set("changes", p.changes).Set("version", p.version).Emit()
}

func TestSharedPage(t *testing.T) {
	qedo.Explore(t, "shared-page.qed", func(diary *qedo.Tracer) qedo.System {
		page := &Page{diary: diary}
		return qedo.System{
			Calls: []qedo.Call{
				{Name: "Writer 1", Run: func() int { return page.Edit(1) }},
				{Name: "Writer 2", Run: func() int { return page.Edit(2) }},
			},
			State: func() map[string]any {
				return map[string]any{"changes": page.changes, "version": page.version}
			},
		}
	}, qedo.ExploreOptions{})
}
