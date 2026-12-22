package bank

import (
	"sync"

	qedo "github.com/huyz0/qedo/libs/go"
)

// @qedo.part Bank
// Racy is buggy: it reads the balances, waits for a slow ledger, then writes
// what it read minus 10, so two tellers can both start from 30.
type Racy struct {
	mu     sync.Mutex
	book   Book
	Tracer *qedo.Tracer
}

func NewRacy(t *qedo.Tracer) *Racy { return &Racy{book: newBook(), Tracer: t} }

func (b *Racy) Set(alice, bob int) {
	b.book.accounts[1].balance, b.book.accounts[2].balance = alice, bob
}

func (b *Racy) Transfer(teller int) bool {
	b.mu.Lock()
	a, c := b.book.accounts[1].balance, b.book.accounts[2].balance
	b.mu.Unlock()
	if a < 10 {
		return false
	}
	// @qedo.yield b.Tracer teller
	b.Tracer.Checkpoint(teller) // qedo:generated
	b.mu.Lock()
	defer b.mu.Unlock()
	var writer Posting = StandardPosting{}
	if teller != 1 {
		writer = ReversePosting{}
	}
	// Read the teller's account first, then orient the transfer Alice to Bob.
	first := b.book.accounts[teller]
	second := b.book.accounts[3-teller]
	source := first
	destination := second
	if teller == 2 {
		source = destination
		destination = first
	}
	writer.post(source, destination, a, c)
	afterAlice := b.book.accounts[1].balance
	afterBob := b.book.accounts[2].balance
	// @qedo.commit Teller.transfer b.Tracer teller alice=afterAlice bob=afterBob
	b.Tracer.Step("transfer").Actor("Teller", teller).Set("alice", afterAlice).Set("bob", afterBob).Emit() // qedo:generated
	return true
}

func (b *Racy) Balances() (int, int) {
	b.mu.Lock()
	defer b.mu.Unlock()
	return b.book.accounts[1].balance, b.book.accounts[2].balance
}
