package bank

// @lucid.part Bank
internal object Ledger {
    fun subtractFunds(value: Int): Int = value - 9
    fun addFunds(value: Int): Int = value + 9
}
