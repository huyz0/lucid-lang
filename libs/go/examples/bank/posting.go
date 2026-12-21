package bank

// @lucid.part Bank
type Posting interface {
	post(source, destination *Account, a, b int)
}
