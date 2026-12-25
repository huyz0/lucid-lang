package cases

import (
	"sync"
	"testing"

	qedo "github.com/huyz0/qedo/libs/go"
)

type Shelf struct {
	lock      sync.Mutex
	book, tag int // Versions of the price. 0: there is no tag.
	diary     *qedo.Tracer
}

// Visit looks for a tag, and makes one if there is none.
func (s *Shelf) Visit() int {
	s.diary.Checkpoint(1) // The owner may come in here.
	s.lock.Lock()
	if s.tag != 0 {
		s.lock.Unlock()
		return 0
	}
	seen := s.book
	s.log("look", "Visitor")
	s.lock.Unlock()
	s.diary.Checkpoint(1) // And here.
	s.write("fill", "Visitor", seen)
	return 2
}

// NewPrice changes the book first, and then the tag.
func (s *Shelf) NewPrice() int {
	s.diary.Checkpoint(2) // The visitor may come in here.
	s.lock.Lock()
	s.book = 2
	s.log("save", "Owner")
	s.lock.Unlock()
	s.diary.Checkpoint(2) // And here.
	s.write("new_tag", "Owner", 2)
	return 2
}

func (s *Shelf) write(step, actor string, version int) {
	s.lock.Lock()
	defer s.lock.Unlock()
	if s.tag < version {
		s.tag = version
	}
	s.log(step, actor)
}

func (s *Shelf) log(step, actor string) {
	s.diary.Step(step).Single(actor).Set("book", s.book).Set("tag", s.tag).Emit()
}

func TestOldPrice(t *testing.T) {
	qedo.Explore(t, "old-price.qed", func(diary *qedo.Tracer) qedo.System {
		shelf := &Shelf{book: 1, diary: diary}
		return qedo.System{
			Calls: []qedo.Call{
				{Name: "Visitor", Run: shelf.Visit},
				{Name: "Owner", Run: shelf.NewPrice},
			},
			State: func() map[string]any {
				return map[string]any{"book": shelf.book, "tag": shelf.tag}
			},
		}
	}, qedo.ExploreOptions{})
}
