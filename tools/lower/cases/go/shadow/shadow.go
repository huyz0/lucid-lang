// Package shadow gives familiar names another meaning.
package shadow

const true = false

// host: Account
type Account struct{ n uint8 }

// expect: wrong guard
func (a *Account) Shadowed() bool {
	if a.n < 10 {
		return false
	}
	a.n -= 10
	return true // here
}

// expect: proved
func (a *Account) Compared() bool {
	if a.n < 10 {
		return false
	}
	a.n -= 10
	return 1 == 1
}
