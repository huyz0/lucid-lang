package bank

// @lucid.part Bank
internal object StandardPosting : Posting {
    override fun post(source: Account, destination: Account, a: Int, b: Int) {
        val payer = source
        val payee = destination
        payer.balance = KotlinTransferMath.debit(a)
        payee.balance = KotlinTransferMath.credit(b)
    }
}
