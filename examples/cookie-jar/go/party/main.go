// Two kids empty one jar at the same time, and the jar keeps a diary.
package main

import (
	"os"
	"sync"
	"time"

	qedo "github.com/huyz0/qedo/libs/go"
)

type SharedJar struct {
	lock           sync.Mutex
	cookies, eaten int
	diary          *qedo.Tracer
}

// Take gives a kid one cookie, or says no when the jar is empty.
func (j *SharedJar) Take(kid int) bool {
	j.lock.Lock()
	defer j.lock.Unlock()
	seen := j.cookies
	if seen == 0 {
		return false
	}
	reachIn()
	j.cookies = seen - 1
	j.eaten++
	j.diary.Step("take").Actor("Kid", kid).Set("cookies", j.cookies).Set("eaten", j.eaten).Emit()
	return true
}

// Getting a cookie out of a jar takes a moment.
func reachIn() { time.Sleep(50 * time.Millisecond) }

func main() {
	jar := &SharedJar{cookies: 3, diary: qedo.NewTracer(qedo.NewJSONLines(os.Stdout))}
	jar.diary.Init().Set("cookies", jar.cookies).Set("eaten", jar.eaten).Emit()
	var kids sync.WaitGroup
	for kid := 1; kid <= 2; kid++ {
		kids.Add(1)
		go func(kid int) {
			defer kids.Done()
			for jar.Take(kid) {
			}
		}(kid)
	}
	kids.Wait()
	jar.diary.End().Set("cookies", jar.cookies).Set("eaten", jar.eaten).Emit()
}
