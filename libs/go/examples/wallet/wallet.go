// Package wallet is examples/wallet.qed in Go: actions with arguments.
package wallet

import "context"

// Coins has a type of its own, so nothing else can be spent by mistake.
type Coins int

// A Wallet holds a few coins and can be locked.
//
// @qedo.package wallet
// @qedo.model Wallet Wallet
// @qedo.state coins unlocked
// @qedo.reset Reset
// @qedo.observe Observe
// @qedo.action spend Spend
// @qedo.action earn Earn
// @qedo.action flip Flip
type Wallet interface {
	Reset(ctx context.Context, coins int, unlocked bool)
	Observe(ctx context.Context) (coins int, unlocked bool)
	Spend(ctx context.Context, n Coins) bool
	Earn(ctx context.Context, lucky bool, n Coins) bool
	Flip() bool
}

// Purse is correct.
type Purse struct {
	coins    int
	unlocked bool
}

func (p *Purse) Reset(_ context.Context, coins int, unlocked bool) {
	p.coins, p.unlocked = coins, unlocked
}

func (p *Purse) Observe(context.Context) (int, bool) { return p.coins, p.unlocked }

func (p *Purse) Spend(_ context.Context, n Coins) bool {
	if !p.unlocked || int(n) > p.coins {
		return false
	}
	p.coins -= int(n)
	return true
}

func (p *Purse) Earn(_ context.Context, lucky bool, n Coins) bool {
	if lucky {
		n *= 2
	}
	if !p.unlocked || p.coins+int(n) > 4 {
		return false
	}
	p.coins += int(n)
	return true
}

func (p *Purse) Flip() bool {
	p.unlocked = !p.unlocked
	return true
}

// Careless is buggy: it looks for a single coin, whatever it spends.
type Careless struct{ Purse }

func (c *Careless) Spend(_ context.Context, n Coins) bool {
	if !c.unlocked || c.coins < 1 {
		return false
	}
	c.coins = max(0, c.coins-int(n))
	return true
}
