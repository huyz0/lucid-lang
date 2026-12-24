import io.github.huyz0.qedo.Explore
import io.github.huyz0.qedo.Tracer
import org.junit.jupiter.api.Test

class RaceTest {
    class SharedJar(val diary: Tracer) {
        var cookies = 3
        var eaten = 0

        fun take(kid: Int): Boolean {
            diary.checkpoint(kid) // Somebody else may come in here.
            synchronized(this) {
                val seen = cookies
                if (seen == 0) return false
                cookies = seen - 1
                eaten++
                diary.step("take").actor("Kid", kid).set("cookies", cookies).set("eaten", eaten).emit()
                return true
            }
        }
    }

    @Test
    fun twoKidsAtOnce() {
        Explore.explore("cookie-jar.qed") { diary ->
            val jar = SharedJar(diary)
            Explore.Calls { mapOf("cookies" to jar.cookies, "eaten" to jar.eaten) }
                .call("Kid 1") { jar.take(1) }
                .call("Kid 2") { jar.take(2) }
        }
    }
}
