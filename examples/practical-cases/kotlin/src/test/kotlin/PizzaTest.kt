import io.github.huyz0.qedo.Explore
import io.github.huyz0.qedo.Tracer
import org.junit.jupiter.api.Test

class PizzaTest {
    enum class Order { Unknown, Waiting, InOven, Cancelled }

    /** Knows about one order. */
    class Kitchen(val diary: Tracer) {
        var order = Order.Unknown

        fun orderArrives() {
            diary.checkpoint(1) // The others may come in here.
            synchronized(this) {
                if (order == Order.Unknown) {
                    order = Order.Waiting
                }
                log("order_arrives")
            }
        }

        fun cancelArrives() {
            diary.checkpoint(2)
            synchronized(this) {
                if (order != Order.InOven) {
                    order = Order.Cancelled
                }
                log("cancel_arrives")
            }
        }

        fun bake(): Boolean {
            diary.checkpoint(3)
            synchronized(this) {
                if (order != Order.Waiting) return false
                order = Order.InOven
                log("bake")
                return true
            }
        }

        private fun log(step: String) {
            diary.step(step).set("order", order).emit()
        }
    }

    @Test
    fun pizzaOrder() {
        Explore.explore("pizza-order.qed") { diary ->
            val kitchen = Kitchen(diary)
            Explore.Calls { mapOf("order" to kitchen.order) }
                .call("Order") { kitchen.orderArrives(); true }
                .call("Cancel") { kitchen.cancelArrives(); true }
                .call("Cook") { kitchen.bake() }
        }
    }
}
