// Package bank holds three implementations of examples/bank.lucid: tellers
// move 10 from Alice to Bob while Alice has at least 10.
package bank

import (
	"sync"
	"time"

	lucid "github.com/huyz0/lucid-lang/libs/go"
)

// A Bank moves money from Alice to Bob.
type Bank interface {
	Set(alice, bob int)
	Transfer(teller int) bool
	Balances() (alice, bob int)
}

// Locked is correct: one lock around the whole transfer, and the step is
// logged while the lock is held.
type Locked struct {
	mu         sync.Mutex
	alice, bob int
	Tracer     *lucid.Tracer
}

func NewLocked(t *lucid.Tracer) *Locked { return &Locked{alice: 30, Tracer: t} }

func (b *Locked) Set(alice, bob int) {
	b.mu.Lock()
	defer b.mu.Unlock()
	b.alice, b.bob = alice, bob
}

func (b *Locked) Transfer(teller int) bool {
	b.mu.Lock()
	defer b.mu.Unlock()
	if b.alice < 10 {
		return false
	}
	b.alice -= 10
	b.bob += 10
	b.Tracer.Step("transfer").Actor("Teller", teller).Set("alice", b.alice).Set("bob", b.bob).Emit()
	return true
}

func (b *Locked) Balances() (int, int) {
	b.mu.Lock()
	defer b.mu.Unlock()
	return b.alice, b.bob
}

// Racy is buggy: it reads the balances, waits for a slow ledger, then writes
// what it read minus 10, so two tellers can both start from 30.
type Racy struct {
	mu         sync.Mutex
	alice, bob int
	Tracer     *lucid.Tracer
}

func NewRacy(t *lucid.Tracer) *Racy { return &Racy{alice: 30, Tracer: t} }

func (b *Racy) Set(alice, bob int) { b.alice, b.bob = alice, bob }

func (b *Racy) Transfer(teller int) bool {
	b.mu.Lock()
	a, c := b.alice, b.bob
	b.mu.Unlock()
	if a < 10 {
		return false
	}
	time.Sleep(20 * time.Millisecond) // the ledger
	b.mu.Lock()
	defer b.mu.Unlock()
	b.alice, b.bob = a-10, c+10
	b.Tracer.Step("transfer").Actor("Teller", teller).Set("alice", b.alice).Set("bob", b.bob).Emit()
	return true
}

func (b *Racy) Balances() (int, int) {
	b.mu.Lock()
	defer b.mu.Unlock()
	return b.alice, b.bob
}

// Strict is buggy: it refuses to empty Alice's account (> where the design
// says >=).
type Strict struct{ *Locked }

func (b Strict) Transfer(teller int) bool {
	if a, _ := b.Balances(); a <= 10 {
		return false
	}
	return b.Locked.Transfer(teller)
}
