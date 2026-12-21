package bank

import io.github.huyz0.lucid.Tracer

// @lucid.part Bank
/** Buggy: reads, waits for a slow ledger, then writes what it read minus 10. */
class RacyBank(private val tracer: Tracer) : Bank {
    private val book = Book()

    override fun set(alice: Int, bob: Int) {
        book.accounts.getValue(1).balance = alice
        book.accounts.getValue(2).balance = bob
    }

    override fun transfer(teller: Int): Boolean {
        val (a, b) = book.accounts.getValue(1).balance to book.accounts.getValue(2).balance
        if (a < 10) return false
        // @lucid.yield tracer teller
        tracer.checkpoint(teller) // lucid:generated
        synchronized(this) {
            val writer: Posting = if (teller == 1) StandardPosting else ReversePosting
            // Read the teller's account first, then orient the transfer Alice to Bob.
            val first = book.accounts.getValue(teller)
            val second = book.accounts.getValue(3 - teller)
            var source = first
            var destination = second
            if (teller == 2) {
                source = destination
                destination = first
            }
            writer.post(source, destination, a, b)
            val afterAlice = book.accounts.getValue(1).balance
            val afterBob = book.accounts.getValue(2).balance
            // @lucid.commit Teller.transfer tracer teller alice=afterAlice bob=afterBob
            tracer.step("transfer").actor("Teller", teller).set("alice", afterAlice).set("bob", afterBob).emit() // lucid:generated
        }
        return true
    }

    override fun balances() = book.accounts.getValue(1).balance to book.accounts.getValue(2).balance
}
