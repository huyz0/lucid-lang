package bank

// @lucid.part Bank
internal object ReversePosting : Posting {
    override fun post(source: Account, destination: Account, a: Int, b: Int) {
        val payer = source
        val payee = destination
        payee.balance = KotlinTransferMath.credit(b)
        payer.balance = KotlinTransferMath.debit(a)
    }
}
