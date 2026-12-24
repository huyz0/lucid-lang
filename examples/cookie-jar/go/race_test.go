package jar

import (
	"sync"
	"testing"

	qedo "github.com/huyz0/qedo/libs/go"
)

type SharedJar struct {
	lock           sync.Mutex
	cookies, eaten int
	diary          *qedo.Tracer
}

func (j *SharedJar) Take(kid int) bool {
	j.diary.Checkpoint(kid) // Somebody else may come in here.
	j.lock.Lock()
	defer j.lock.Unlock()
	seen := j.cookies
	if seen == 0 {
		return false
	}
	j.cookies = seen - 1
	j.eaten++
	j.diary.Step("take").Actor("Kid", kid).Set("cookies", j.cookies).Set("eaten", j.eaten).Emit()
	return true
}

func TestTwoKidsAtOnce(t *testing.T) {
	qedo.Explore(t, "cookie-jar.qed", func(diary *qedo.Tracer) qedo.System {
		jar := &SharedJar{cookies: 3, diary: diary}
		return qedo.System{
			Calls: []qedo.Call{
				qedo.OneStep("Kid 1", func() bool { return jar.Take(1) }),
				qedo.OneStep("Kid 2", func() bool { return jar.Take(2) }),
			},
			State: func() map[string]any {
				return map[string]any{"cookies": jar.cookies, "eaten": jar.eaten}
			},
		}
	}, qedo.ExploreOptions{})
}
