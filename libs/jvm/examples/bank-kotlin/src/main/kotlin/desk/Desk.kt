// examples/desk.qed in Kotlin: a class without methods for tests.
package desk

import java.util.concurrent.atomic.AtomicBoolean

enum class Kid { ana, ben }

// @qedo.model Help_desk Desk
// @qedo.field now helping
// @qedo.action Kid.join join
// @qedo.action call call
// @qedo.action finish finish
// @qedo.action close close
open class Desk {
    val open = AtomicBoolean(true)
    private val waiting = ArrayDeque<Kid>()
    var helping: Kid? = null
        protected set
    val helped = mutableSetOf<Kid>()

    /** The kids in line, the next one first. */
    fun getLine(): List<Kid> = waiting

    /** Puts a kid at the end of the line. */
    fun join(kid: Kid): Boolean =
        open.get() && kid !in waiting && waiting.add(kid)

    /** Helps the first kid of the line. */
    fun call(): Boolean {
        if (helping != null) return false
        helping = waiting.removeFirstOrNull()
        return helping != null
    }

    /** Says goodbye to the kid. */
    open fun finish(): Boolean {
        val kid = helping ?: return false
        helped.add(kid)
        helping = null
        return true
    }

    /** Lets nobody else join. */
    fun close(): Boolean = open.getAndSet(false)
}

/** Buggy: a kid that leaves is not noted. */
class Forgetful : Desk() {
    override fun finish(): Boolean {
        val busy = helping != null
        helping = null
        return busy
    }
}
