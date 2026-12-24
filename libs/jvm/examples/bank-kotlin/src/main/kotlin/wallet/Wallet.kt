// examples/wallet.qed in Kotlin: actions with arguments.
package wallet

// @qedo.package wallet
// @qedo.model Wallet Wallet
// @qedo.state coins unlocked
// @qedo.reset reset
// @qedo.observe observe
// @qedo.action spend spend
// @qedo.action earn earn
// @qedo.action flip flip
interface Wallet {
    fun reset(coins: Int, unlocked: Boolean)
    fun observe(): Pair<Int, Boolean>
    fun spend(n: Long): Boolean
    fun earn(lucky: Boolean, n: Int): Boolean
    fun flip(): Boolean
}

/** Correct. */
open class Purse : Wallet {
    protected var coins = 0
    protected var unlocked = false

    override fun reset(coins: Int, unlocked: Boolean) {
        this.coins = coins
        this.unlocked = unlocked
    }

    override fun observe() = coins to unlocked

    override fun spend(n: Long): Boolean {
        if (!unlocked || n > coins) return false
        coins -= n.toInt()
        return true
    }

    override fun earn(lucky: Boolean, n: Int): Boolean {
        val gain = if (lucky) 2 * n else n
        if (!unlocked || coins + gain > 4) return false
        coins += gain
        return true
    }

    override fun flip(): Boolean {
        unlocked = !unlocked
        return true
    }
}

/** Buggy: it looks for a single coin, whatever it spends. */
class Careless : Purse() {
    override fun spend(n: Long): Boolean {
        if (!unlocked || coins < 1) return false
        coins = maxOf(0, coins - n.toInt())
        return true
    }
}
