package bank

import io.github.huyz0.lucid.Tracer

/** Moves money from Alice to Bob, 10 at a time (examples/bank.lucid). */
interface Bank {
    fun set(alice: Int, bob: Int)
    fun transfer(teller: Int): Boolean
    fun balances(): Pair<Int, Int>
}

/** Correct: one lock around the whole transfer; the step is logged inside it. */
open class LockedBank(private val tracer: Tracer) : Bank {
    private var alice = 30
    private var bob = 0

    @Synchronized override fun set(alice: Int, bob: Int) {
        this.alice = alice
        this.bob = bob
    }

    @Synchronized override fun transfer(teller: Int): Boolean {
        if (alice < 10) return false
        alice -= 10
        bob += 10
        tracer.step("transfer").actor("Teller", teller).set("alice", alice).set("bob", bob).emit()
        return true
    }

    @Synchronized override fun balances() = alice to bob
}

/** Buggy: reads, waits for a slow ledger, then writes what it read minus 10. */
class RacyBank(private val tracer: Tracer) : Bank {
    @Volatile private var alice = 30
    @Volatile private var bob = 0

    override fun set(alice: Int, bob: Int) {
        this.alice = alice
        this.bob = bob
    }

    override fun transfer(teller: Int): Boolean {
        val (a, b) = alice to bob
        if (a < 10) return false
        Thread.sleep(20) // the ledger
        synchronized(this) {
            alice = a - 10
            bob = b + 10
            tracer.step("transfer").actor("Teller", teller).set("alice", alice).set("bob", bob).emit()
        }
        return true
    }

    override fun balances() = alice to bob
}

/** Buggy: refuses to empty Alice's account (`>` where the design says `>=`). */
class StrictBank(tracer: Tracer) : LockedBank(tracer) {
    override fun transfer(teller: Int): Boolean = balances().first > 10 && super.transfer(teller)
}
