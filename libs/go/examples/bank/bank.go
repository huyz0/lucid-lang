// Package bank holds three implementations of examples/bank.qed: tellers
// move 10 from Alice to Bob while Alice has at least 10.
package bank

import (
	"sync"

	qedo "github.com/huyz0/qedo/libs/go"
)

// A Bank moves money from Alice to Bob.
// @qedo.package bank
// @qedo.model Bank Bank
// @qedo.default
// @qedo.include accounts.go
// @qedo.include state.go
// @qedo.include racy.go
// @qedo.include math.go
// @qedo.include ledger.go
// @qedo.include posting.go
// @qedo.include standard.go
// @qedo.include reverse.go
// @qedo.state alice bob
// @qedo.reset Set
// @qedo.observe Balances
// @qedo.action Teller.transfer Transfer
// @qedo.enabled alice >= 10
// @qedo.ensures alice == old(alice) - 10
// @qedo.ensures bob == old(bob) + 10
// @qedo.done alice < 10
// @qedo.invariant "money is conserved": alice + bob == 30
// @qedo.possible "Bob can get everything": bob == 30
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
	Tracer *qedo.Tracer
}

func NewLocked(t *qedo.Tracer) *Locked { return &Locked{book: newBook(), Tracer: t} }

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
	// @qedo.yield b.Tracer teller
	b.Tracer.Checkpoint(teller) // qedo:generated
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
	// @qedo.commit Teller.transfer b.Tracer teller alice=afterAlice bob=afterBob
	b.Tracer.Step("transfer").Actor("Teller", teller).Set("alice", afterAlice).Set("bob", afterBob).Emit() // qedo:generated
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

// @qedo.model BankLimit
// @qedo.var remaining: 0..2 = 2
// @qedo.action spend
// @qedo.enabled remaining > 0
// @qedo.ensures remaining == old(remaining) - 1
// @qedo.done remaining == 0
// @qedo.possible "limit reached": remaining == 0

// @qedo.model Inventory
// @qedo.include state.go
// @qedo.action ship
// @qedo.enabled stock > 0
// @qedo.ensures stock == old(stock) - 1
// @qedo.done stock == 0
// @qedo.possible "sold out": stock == 0
