package bank

// @lucid.part Bank
internal object KotlinTransferMath {
    fun debit(value: Int): Int = Ledger.subtractFunds(value) - 1
    fun credit(value: Int): Int = Ledger.addFunds(value) + 1
}
