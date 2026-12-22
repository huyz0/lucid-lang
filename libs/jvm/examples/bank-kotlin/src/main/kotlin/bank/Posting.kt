package bank

// @qedo.part Bank
internal interface Posting {
    fun post(source: Account, destination: Account, a: Int, b: Int)
}
