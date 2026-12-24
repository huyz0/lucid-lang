import io.github.huyz0.qedo.Sinks
import io.github.huyz0.qedo.Tracer
import kotlin.concurrent.thread

class SharedJar {
    var cookies = 3
    var eaten = 0
    val diary = Tracer(Sinks.jsonLines(System.out))

    /** Gives a kid one cookie, or says no when the jar is empty. */
    @Synchronized
    fun take(kid: Int): Boolean {
        val seen = cookies
        if (seen == 0) return false
        reachIn()
        cookies = seen - 1
        eaten++
        diary.step("take").actor("Kid", kid).set("cookies", cookies).set("eaten", eaten).emit()
        return true
    }
}

/** Getting a cookie out of a jar takes a moment. */
fun reachIn() = Thread.sleep(50)

/** Two kids empty one jar at the same time, and the jar keeps a diary. */
fun main() {
    val jar = SharedJar()
    jar.diary.init().set("cookies", jar.cookies).set("eaten", jar.eaten).emit()
    val kids = (1..2).map { kid -> thread { while (jar.take(kid)) {} } }
    kids.forEach { it.join() }
    jar.diary.end().set("cookies", jar.cookies).set("eaten", jar.eaten).emit()
}
