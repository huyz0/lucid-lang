// Package cases holds methods that take 10 from an account, in many shapes.
package cases

import (
	"errors"
	"fmt"
	"log"
	"os"
	"sync"
	"sync/atomic"
)

// host: Account
type Account struct {
	mu     sync.Mutex
	read   sync.RWMutex
	n      int32
	calls  int
	name   string
	other  *Account
	hook   func()
	list   []int32
	table  map[int]int
	events chan int
	flag   atomic.Bool
	inner  Inner
}

type Inner struct{ n int32 }

type Base struct{ calls int }

var ErrLow = errors.New("low")
var Shared Account
var total int32

// expect: proved every access holds the lock mu
func (a *Account) Locked() bool {
	a.mu.Lock()
	defer a.mu.Unlock()
	if a.n < 10 {
		return false
	}
	a.n -= 10
	return true
}

// expect: proved concurrent calls may interleave
func (a *Account) Split() bool {
	a.mu.Lock()
	ok := a.n >= 10
	a.mu.Unlock()
	if !ok {
		return false
	}
	a.mu.Lock()
	a.n -= 10
	a.mu.Unlock()
	return true
}

// expect: proved concurrent calls may interleave
func (a *Account) ReadLocked() bool {
	a.read.RLock()
	defer a.read.RUnlock()
	if a.n < 10 {
		return false
	}
	a.n -= 10
	return true
}

// expect: unsupported calls TryLock
func (a *Account) TryLocked() bool {
	return a.mu.TryLock()
}

// expect: unsupported cannot tell which lock is used
func (a *Account) OtherLock() bool {
	a.other.mu.Lock()
	return true
}

// expect: unsupported defer other than Unlock
func (a *Account) SometimesDeferred(k int) bool {
	a.mu.Lock()
	if k > 0 {
		defer a.mu.Unlock()
	}
	return true
}

// expect: wrong guard
func (a *Account) WrongGuard() bool {
	if a.n < 11 {
		return false // here
	}
	a.n -= 10
	return true
}

// expect: wrong update
func (a *Account) WrongUpdate() bool {
	if a.n < 10 {
		return false
	}
	a.n -= 9 // here
	return true
}

// expect: proved
func (a *Account) Pointer() bool {
	p := &a.n
	if *p < 10 {
		return false
	}
	*p -= 10
	return true
}

// expect: wrong update
func (a *Account) PointerWrong() bool {
	if a.n < 10 {
		return false
	}
	p := &a.n
	a.n -= 10
	*p = 5 // here
	return true
}

// expect: proved
func (a *Account) Elsewhere() bool {
	if a.n < 10 {
		return false
	}
	a.n -= 10
	a.other.calls = 3
	a.calls++
	a.inner.n = 3
	a.list[0] = 3
	total = 3
	return true
}

// expect: unsupported a write to n through another reference
func (a *Account) Alias() bool {
	if a.n < 10 {
		return false
	}
	a.n -= 10
	a.other.n = 3
	return true
}

// expect: unsupported a write to n through another reference
func (a *Account) AliasParameter(b *Account) bool {
	if a.n < 10 {
		return false
	}
	a.n -= 10
	b.n = 3
	return true
}

// expect: unsupported a write to n through another reference
func (a *Account) AliasGlobal() bool {
	if a.n < 10 {
		return false
	}
	a.n -= 10
	Shared.n = 3
	return true
}

// expect: unsupported through another reference
func (a *Account) AliasPointer(p *int32) bool {
	if a.n < 10 {
		return false
	}
	a.n -= 10
	*p = 3
	return true
}

// expect: unsupported a new object becomes reachable
func (a *Account) Escape() bool {
	b := &Account{n: a.n}
	a.other = b
	b.n = 3
	return true
}

// expect: unsupported a new object becomes reachable
func (a *Account) EscapeElement(all []*Account) bool {
	b := &Account{n: a.n}
	all[0] = b
	b.n = 3
	return true
}

// expect: unsupported chosen at run time
func (a *Account) Hook() bool {
	if a.n < 10 {
		return false
	}
	a.n -= 10
	a.hook()
	return true
}

// expect: proved
func (a *Account) Loop() bool {
	if a.n < 10 {
		return false
	}
	for i := 0; i < 10; i++ {
		a.n--
	}
	return true
}

// expect: wrong update
func (a *Account) LoopWrong() bool {
	if a.n < 10 {
		return false
	}
	for i := 0; i <= 10; i++ {
		a.n-- // here
	}
	return true
}

// expect: unsupported a loop that can run more than 32 times
func (a *Account) LoopUnbounded(k int) bool {
	if a.n < 10 {
		return false
	}
	for i := 0; i < k; i++ {
		a.n--
	}
	return true
}

// expect: proved
func (a *Account) Swap() bool {
	x, y := a.n, int32(10)
	for i := 0; i < 2; i++ {
		x, y = y, x
	}
	if x < y {
		return false
	}
	a.n = x - y
	return true
}

// expect: proved the error variable ErrLow is not nil
func (a *Account) Error() error {
	if a.n < 10 {
		return ErrLow
	}
	a.n -= 10
	return nil
}

// expect: proved fmt.Errorf does not change the state
func (a *Account) ErrorText() error {
	if a.n < 10 {
		return fmt.Errorf("only %d left", a.n)
	}
	a.n -= 10
	return nil
}

// expect: wrong refusal-after-write
func (a *Account) ErrorAfterWrite() error {
	if a.n < 10 {
		a.n = 0 // here
		return ErrLow
	}
	a.n -= 10
	return nil
}

// expect: proved the result is not compared with the model
func (a *Account) Nothing() {
	if a.n >= 10 {
		a.n -= 10
	}
}

// expect: proved a call the model refuses may fail (panic)
func (a *Account) Panic() {
	if a.n < 10 {
		panic("low")
	}
	a.n -= 10
}

// expect: wrong failure
func (a *Account) PanicWrong() {
	if a.n <= 10 {
		panic("low") // here
	}
	a.n -= 10
}

// expect: unsupported copies a whole struct
func (a *Account) Whole(b *Account) bool {
	a.inner = b.inner
	return true
}

// expect: unsupported starts a goroutine
func (a *Account) Goroutine() bool {
	go a.Nothing()
	return true
}

// expect: unsupported calls a closure
func (a *Account) Closure() bool {
	f := func() { a.n -= 10 }
	f()
	return true
}

// expect: unsupported defer other than Unlock
func (a *Account) Deferred() bool {
	defer a.Nothing()
	return true
}

// expect: unsupported uses a channel
func (a *Account) Send() bool {
	a.events <- 1
	return true
}

// expect: unsupported uses a map
func (a *Account) Map() bool {
	a.table[1] = 2
	return true
}

// expect: unsupported uses a type assertion
func (a *Account) Assertion(v any) bool {
	_ = v.(int)
	return true
}

// expect: unsupported calls nest too deeply
func (a *Account) Recursive(k int) bool {
	return a.Recursive(k)
}

// expect: wrong update
func (a *Account) Truncated() bool {
	if a.n < 10 {
		return false
	}
	a.n = int32(int8(a.n - 10)) // here
	return true
}

// expect: proved
func (a *Account) Copy() bool {
	b := &Inner{n: a.n}
	if b.n < 10 {
		return false
	}
	b.n -= 10
	a.n = b.n
	return true
}

func (a *Account) low(limit int32) bool { return a.n < limit }

func (a *Account) spend(by int32) (left int32, ok bool) {
	a.n -= by
	return a.n, true
}

// expect: proved
func (a *Account) Helpers() bool {
	if a.low(10) {
		return false
	}
	a.spend(10)
	log.Printf("%s has %d left", a.name, a.n)
	return true
}

// expect: proved
func (a *Account) Negated() bool {
	if !(a.n >= 10) || a.n+(-10) < 0 {
		return false
	}
	a.n = -(10 - a.n)
	return true
}

// expect: unsupported depends on a value the proof does not track
func (a *Account) Division() bool {
	if a.n < 10 {
		return false
	}
	a.n -= 10
	return a.n/2 >= 0 && a.n < 500
}

// expect: unsupported has no Go body
func (a *Account) Exit() bool {
	os.Exit(1)
	return true
}
