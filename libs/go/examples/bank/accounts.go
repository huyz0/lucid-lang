package bank

// @lucid.part Bank
type Account struct{ balance int }
type Book struct{ accounts map[int]*Account }

func newBook() Book {
	return Book{accounts: map[int]*Account{
		1: {balance: initialAlice},
		2: {balance: 0},
	}}
}

func (b *Book) openAccount(id int) bool {
	if id <= 2 || b.accounts[id] != nil {
		return false
	}
	b.accounts[id] = &Account{balance: 0}
	return true
}

func (b *Book) closeAccount(id int) bool {
	if id <= 2 || b.accounts[id] == nil {
		return false
	}
	if b.accounts[id].balance != 0 {
		return false
	}
	delete(b.accounts, id)
	return true
}
