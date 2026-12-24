// examples/stand.qed in Kotlin: methods that say in different ways that they refused.
package stand

// @qedo.model Lemonade_stand Stand
// @qedo.state cups
// @qedo.reset reset
// @qedo.observe cups
// @qedo.action pour pour
// @qedo.action sell sell
// @qedo.action give give
// @qedo.action spill spill
open class Stand {
    protected var count = 0

    fun reset(cups: Int) {
        count = cups
    }

    fun cups(): Int = count

    /** Throws if the cups do not fit. */
    open fun pour(n: Int) {
        check(count + n <= 3) { "there is no room for more cups" }
        count += n
    }

    /** The price of a cup. Throws if there is none. */
    open fun sell(): Int {
        check(count > 0) { "sold out" }
        count--
        return 25
    }

    /** Whether there were enough cups. */
    fun give(n: Int) = (n <= count).also { if (it) count -= n }

    fun spill() {
        count = 0
    }
}

/** Buggy: it fills the last cups before it notices that there are too many. */
class Hasty : Stand() {
    override fun pour(n: Int) {
        val all = count + n
        count = minOf(all, 3)
        check(all <= 3) { "there is no room for more cups" }
    }
}

/** Buggy: a mistake in the code is not a refusal. */
class Broken : Stand() {
    override fun sell(): Int {
        if (count == 0) return listOf<Int>()[0]
        return super.sell()
    }
}
