import io.github.huyz0.qedo.Explore
import io.github.huyz0.qedo.Tracer
import org.junit.jupiter.api.Test

class ClickTest {
    class Bank(val diary: Tracer) {
        var paid = false
        var charged = 0

        /** Takes the money for the robot, but only once. */
        fun pay(click: Int): Boolean {
            diary.checkpoint(click) // Another click may come in here.
            synchronized(this) {
                val seen = paid
                if (!seen) {
                    paid = true
                    charged++
                }
                diary.step("pay").actor("Click", click).set("paid", paid).set("charged", charged).emit()
                return true
            }
        }
    }

    @Test
    fun doubleClick() {
        Explore.explore("double-click.qed") { diary ->
            val bank = Bank(diary)
            Explore.Calls { mapOf("paid" to bank.paid, "charged" to bank.charged) }
                .call("Click 1") { bank.pay(1) }
                .call("Click 2") { bank.pay(2) }
        }
    }
}
