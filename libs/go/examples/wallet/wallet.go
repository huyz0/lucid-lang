// Package wallet is examples/wallet.qed in Go: actions with arguments.
package wallet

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
	Reset(coins int, unlocked bool)
	Observe() (coins int, unlocked bool)
	Spend(n int) bool
	Earn(n int, lucky bool) bool
	Flip() bool
}

// Purse is correct.
type Purse struct {
	coins    int
	unlocked bool
}

func (p *Purse) Reset(coins int, unlocked bool) { p.coins, p.unlocked = coins, unlocked }

func (p *Purse) Observe() (int, bool) { return p.coins, p.unlocked }

func (p *Purse) Spend(n int) bool {
	if !p.unlocked || n > p.coins {
		return false
	}
	p.coins -= n
	return true
}

func (p *Purse) Earn(n int, lucky bool) bool {
	if lucky {
		n *= 2
	}
	if !p.unlocked || p.coins+n > 4 {
		return false
	}
	p.coins += n
	return true
}

func (p *Purse) Flip() bool {
	p.unlocked = !p.unlocked
	return true
}

// Careless is buggy: it looks for a single coin, whatever it spends.
type Careless struct{ Purse }

func (c *Careless) Spend(n int) bool {
	if !c.unlocked || c.coins < 1 {
		return false
	}
	c.coins = max(0, c.coins-n)
	return true
}
