// Package bank holds three implementations of examples/bank.lucid: tellers
// move 10 from Alice to Bob while Alice has at least 10.
package bank

import (
	"sync"

	lucid "github.com/huyz0/lucid-lang/libs/go"
)

// A Bank moves money from Alice to Bob.
// @lucid.package bank
// @lucid.model Bank Bank
// @lucid.default
// @lucid.include accounts.go
// @lucid.include state.go
// @lucid.include racy.go
// @lucid.include math.go
// @lucid.include ledger.go
// @lucid.include posting.go
// @lucid.include standard.go
// @lucid.include reverse.go
// @lucid.state alice bob
// @lucid.reset Set
// @lucid.observe Balances
// @lucid.action Teller.transfer Transfer
// @lucid.enabled alice >= 10
// @lucid.ensures alice == old(alice) - 10
// @lucid.ensures bob == old(bob) + 10
// @lucid.done alice < 10
// @lucid.invariant "money is conserved": alice + bob == 30
// @lucid.possible "Bob can get everything": bob == 30
type Bank interface {
	Set(alice, bob int)
	Transfer(teller int) bool
	Balances() (alice, bob int)
}

// Locked is correct: one lock around the whole transfer, and the step is
// logged while the lock is held.
type Locked struct {
	mu     sync.Mutex
	book   Book
	Tracer *lucid.Tracer
}

func NewLocked(t *lucid.Tracer) *Locked { return &Locked{book: newBook(), Tracer: t} }

func (b *Locked) OpenAccount(id int) bool {
	b.mu.Lock()
	defer b.mu.Unlock()
	return b.book.openAccount(id)
}

func (b *Locked) CloseAccount(id int) bool {
	b.mu.Lock()
	defer b.mu.Unlock()
	return b.book.closeAccount(id)
}

func (b *Locked) Set(alice, bob int) {
	b.mu.Lock()
	defer b.mu.Unlock()
	b.book.accounts[1].balance, b.book.accounts[2].balance = alice, bob
}

func (b *Locked) Transfer(teller int) bool {
	// @lucid.yield b.Tracer teller
	b.Tracer.Checkpoint(teller) // lucid:generated
	b.mu.Lock()
	defer b.mu.Unlock()
	if b.book.accounts[1].balance < 10 {
		return false
	}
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
	writer.post(source, destination, b.book.accounts[1].balance, b.book.accounts[2].balance)
	afterAlice := b.book.accounts[1].balance
	afterBob := b.book.accounts[2].balance
	// @lucid.commit Teller.transfer b.Tracer teller alice=afterAlice bob=afterBob
	b.Tracer.Step("transfer").Actor("Teller", teller).Set("alice", afterAlice).Set("bob", afterBob).Emit() // lucid:generated
	return true
}

func (b *Locked) Balances() (int, int) {
	b.mu.Lock()
	defer b.mu.Unlock()
	return b.book.accounts[1].balance, b.book.accounts[2].balance
}

func (b *Locked) BalanceOf(id int) (int, bool) {
	b.mu.Lock()
	defer b.mu.Unlock()
	a := b.book.accounts[id]
	if a == nil {
		return 0, false
	}
	return a.balance, true
}

func (b *Locked) TransferBetween(teller, from, to, amount int) bool {
	b.mu.Lock()
	oldSource := b.book.accounts[from]
	oldTarget := b.book.accounts[to]
	b.mu.Unlock()
	b.Tracer.Checkpoint(teller)
	b.mu.Lock()
	defer b.mu.Unlock()
	source := b.book.accounts[from]
	target := b.book.accounts[to]
	if source == nil || target == nil {
		return false
	}
	if oldSource != source {
		return false
	}
	if oldTarget != target {
		return false
	}
	if from == to || amount <= 0 || source.balance < amount || target.balance > 2147483647-amount {
		return false
	}
	source.balance -= amount
	target.balance += amount
	return true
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

// @lucid.model BankLimit
// @lucid.var remaining: 0..2 = 2
// @lucid.action spend
// @lucid.enabled remaining > 0
// @lucid.ensures remaining == old(remaining) - 1
// @lucid.done remaining == 0
// @lucid.possible "limit reached": remaining == 0

// @lucid.model Inventory
// @lucid.include state.go
// @lucid.action ship
// @lucid.enabled stock > 0
// @lucid.ensures stock == old(stock) - 1
// @lucid.done stock == 0
// @lucid.possible "sold out": stock == 0
