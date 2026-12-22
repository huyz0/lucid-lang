package cases

import java.util.concurrent.locks.ReentrantLock
import kotlin.concurrent.withLock

/** Methods that take 10 from an account, in many shapes. */
// host: Account
class Account(private var n: Int, private val other: Account?) {
    private val lock = ReentrantLock()
    private val monitor = Any()
    private var calls = 0
    private var hook: () -> Unit = {}
    private val items = mutableMapOf<Int, Int>()

    private var guarded: Int
        get() = n
        set(value) {
            n = if (value < 0) 0 else value
        }

    // expect: proved every access holds the lock lock
    fun locked(): Boolean = lock.withLock {
        if (n < 10) return false
        n -= 10
        true
    }

    // expect: proved every access holds the lock monitor
    fun lockedBlock(): Boolean {
        synchronized(monitor) {
            if (n < 10) return false
            n -= 10
        }
        return true
    }

    // expect: proved every access holds the lock of the receiver
    @Synchronized
    fun lockedMethod(): Boolean {
        if (n < 10) return false
        n -= 10
        return true
    }

    // expect: wrong guard
    fun wrongGuard(): Boolean {
        if (n <= 10) return false // here
        n -= 10
        return true
    }

    // expect: proved a call the model refuses may fail (exception)
    fun required() {
        require(n >= 10) { "only $n" }
        n -= 10
        println("now $n")
    }

    // expect: proved
    fun chosen(): Boolean =
        when {
            n >= 10 -> {
                n -= 10
                true
            }
            else -> false
        }

    // expect: proved
    fun properties(): Boolean {
        if (guarded < 10) return false
        guarded -= 10
        return true
    }

    // expect: proved
    fun scoped(): Boolean {
        val left = n.let { it - 10 }
        return if (left < 0) false else true.also { n = left }
    }

    // expect: proved
    fun repeated(): Boolean {
        if (n < 10) return false
        repeat(10) { n-- }
        for (i in 1..3) calls += i
        return true
    }

    // expect: proved
    internal fun moduleOnly(): Boolean {
        if (n < 10) return false
        n -= 10
        other?.calls = 3
        return true
    }

    // expect: unsupported a write to n through another reference
    fun alias(): Boolean {
        if (!take()) return false
        other?.n = 3
        return true
    }

    // expect: unsupported calls kotlin.jvm.functions.Function0.invoke
    fun callback(): Boolean {
        hook()
        return true
    }

    // expect: unsupported calls java.util.Map.put
    fun collection(): Boolean {
        items[1] = 2
        return true
    }

    // expect: proved
    fun parameter(name: String, extra: Long): Boolean {
        if (n < 10 || name.length < 0 && extra > 0) return n >= 10 && take()
        return take()
    }

    private fun take(): Boolean {
        if (n < 10) return false
        n -= 10
        return true
    }
}

/** A setter that writes another field. */
// host: Linked
class Linked {
    private var other = 0
    private var n = 30
        set(value) {
            field = value
            other = 99
        }

    // expect: proved
    fun unrelated(): Boolean {
        if (n < 10) return false
        n -= 10
        return true
    }
}
