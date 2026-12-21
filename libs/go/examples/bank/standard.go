package bank

// @lucid.part Bank
type StandardPosting struct{}

func (StandardPosting) post(source, destination *Account, a, b int) {
	payer := source
	payee := destination
	payer.balance = debit(a)
	payee.balance = credit(b)
}
