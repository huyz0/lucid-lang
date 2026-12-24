// Package jar is a cookie jar that follows the model in jar.qed.
package jar

import "sync"

// Cookies is what the model describes. Qedo calls these methods.
type Cookies interface {
	Reset(cookies int)
	Observe() int
	Take(kid int) bool
}

// Jar is a jar that several kids can use at once.
type Jar struct {
	mu      sync.Mutex
	cookies int
}

func (j *Jar) Reset(cookies int) {
	j.mu.Lock()
	defer j.mu.Unlock()
	j.cookies = cookies
}

func (j *Jar) Observe() int {
	j.mu.Lock()
	defer j.mu.Unlock()
	return j.cookies
}

// Take gives a kid a cookie, or returns false if there is none.
func (j *Jar) Take(kid int) bool {
	j.mu.Lock()
	defer j.mu.Unlock()
	if j.cookies == 0 {
		return false
	}
	j.cookies--
	return true
}
