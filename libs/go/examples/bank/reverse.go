package bank

// @lucid.part Bank
type ReversePosting struct{}

func (ReversePosting) post(source, destination *Account, a, b int) {
	payer := source
	payee := destination
	payee.balance = credit(b)
	payer.balance = debit(a)
}
