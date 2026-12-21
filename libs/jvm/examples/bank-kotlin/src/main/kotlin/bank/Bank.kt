package bank

import io.github.huyz0.lucid.Tracer

/** Moves money from Alice to Bob, 10 at a time (examples/bank.lucid). */
// @lucid.package bank
// @lucid.model Bank Bank
// @lucid.default
// @lucid.include Accounts.kt
// @lucid.include BankState.kt
// @lucid.include RacyBank.kt
// @lucid.include TransferMath.kt
// @lucid.include Ledger.kt
// @lucid.include Posting.kt
// @lucid.include StandardPosting.kt
// @lucid.include ReversePosting.kt
// @lucid.state alice bob
// @lucid.reset set
// @lucid.observe balances
// @lucid.action Teller.transfer transfer
// @lucid.enabled alice >= 10
// @lucid.ensures alice == old(alice) - 10
// @lucid.ensures bob == old(bob) + 10
// @lucid.done alice < 10
// @lucid.invariant "money is conserved": alice + bob == 30
// @lucid.possible "Bob can get everything": bob == 30
interface Bank {
    fun set(alice: Int, bob: Int)
    fun transfer(teller: Int): Boolean
    fun balances(): Pair<Int, Int>
}

/** Correct: one lock around the whole transfer; the step is logged inside it. */
open class LockedBank(private val tracer: Tracer) : Bank {
    private val book = Book()

    @Synchronized fun openAccount(id: Int) = book.openAccount(id)
    @Synchronized fun closeAccount(id: Int) = book.closeAccount(id)

    @Synchronized override fun set(alice: Int, bob: Int) {
        book.accounts.getValue(1).balance = alice
        book.accounts.getValue(2).balance = bob
    }

    override fun transfer(teller: Int): Boolean {
        // @lucid.yield tracer teller
        tracer.checkpoint(teller) // lucid:generated
        synchronized(this) {
            if (book.accounts.getValue(1).balance < 10) return false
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
            writer.post(source, destination, book.accounts.getValue(1).balance, book.accounts.getValue(2).balance)
            val afterAlice = book.accounts.getValue(1).balance
            val afterBob = book.accounts.getValue(2).balance
            // @lucid.commit Teller.transfer tracer teller alice=afterAlice bob=afterBob
            tracer.step("transfer").actor("Teller", teller).set("alice", afterAlice).set("bob", afterBob).emit() // lucid:generated
            return true
        }
    }

    @Synchronized override fun balances() = book.accounts.getValue(1).balance to book.accounts.getValue(2).balance
    @Synchronized fun balanceOf(id: Int): Int? = book.accounts[id]?.balance

    fun transferBetween(teller: Int, from: Int, to: Int, amount: Int): Boolean {
        val oldSource: Account?
        val oldTarget: Account?
        synchronized(this) {
            oldSource = book.accounts[from]
            oldTarget = book.accounts[to]
        }
        tracer.checkpoint(teller)
        synchronized(this) {
            val source = book.accounts[from] ?: return false
            val target = book.accounts[to] ?: return false
            if (oldSource !== source) return false
            if (oldTarget !== target) return false
            if (from == to || amount <= 0 || source.balance < amount || target.balance > 2147483647 - amount) return false
            source.balance -= amount
            target.balance += amount
            return true
        }
    }

}

/** Buggy: refuses to empty Alice's account (`>` where the design says `>=`). */
class StrictBank(tracer: Tracer) : LockedBank(tracer) {
    override fun transfer(teller: Int): Boolean = balances().first > 10 && super.transfer(teller)
}

// @lucid.model BankLimit
// @lucid.var remaining: 0..2 = 2
// @lucid.action spend
// @lucid.enabled remaining > 0
// @lucid.ensures remaining == old(remaining) - 1
// @lucid.done remaining == 0
// @lucid.possible "limit reached": remaining == 0

// @lucid.model Inventory
// @lucid.include BankState.kt
// @lucid.action ship
// @lucid.enabled stock > 0
// @lucid.ensures stock == old(stock) - 1
// @lucid.done stock == 0
// @lucid.possible "sold out": stock == 0
