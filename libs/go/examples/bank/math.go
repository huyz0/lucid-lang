package bank

// @lucid.part Bank
func debit(value int) int {
	return subtractFunds(value) - 1
}

func credit(value int) int {
	return addFunds(value) + 1
}
