import io.github.huyz0.qedo.Explore
import io.github.huyz0.qedo.Tracer
import org.junit.jupiter.api.Test

class SeatTest {
    /** One seat, and a bank that can hold money. Seat 0: nobody has it. */
    class Theatre(val diary: Tracer) {
        var seat = 0
        var sold = false
        val held = mutableSetOf<Int>()
        val paid = mutableSetOf<Int>()

        /** Returns whether the guest got the seat. They may still lose it again. */
        fun buy(guest: Int): Boolean {
            diary.checkpoint(guest) // The others may come in here.
            if (!takeSeat(guest)) return false
            diary.checkpoint(guest) // And here, on the way to the bank.
            holdMoney(guest)
            diary.checkpoint(guest) // And here, on the way back.
            finish(guest)
            return true
        }

        @Synchronized
        private fun takeSeat(guest: Int): Boolean {
            if (seat != 0) return false
            seat = guest
            log(diary.step("take_seat").actor("Guest", guest))
            return true
        }

        @Synchronized
        private fun holdMoney(guest: Int) {
            held.add(guest)
            log(diary.step("hold_money").actor("Guest", guest))
        }

        @Synchronized
        private fun finish(guest: Int) {
            val mine = seat == guest
            if (mine) sold = true
            log(diary.step("sell").actor("Guest", guest))

            // Nobody can take a sold seat, so what we know stays true.
            held.remove(guest)
            if (mine) paid.add(guest)
            log(diary.step("settle").actor("Guest", guest))
        }

        fun timeIsUp(): Boolean {
            diary.checkpoint(3)
            synchronized(this) {
                if (seat == 0 || sold) return false
                seat = 0
                log(diary.step("time_is_up"))
                return true
            }
        }

        fun state() = mapOf("seat" to seat, "sold" to sold, "held" to held, "paid" to paid)

        private fun log(entry: Tracer.Event) {
            for ((name, value) in state()) entry.set(name, value)
            entry.emit()
        }
    }

    @Test
    fun oneSeat() {
        Explore.explore("one-seat.qed") { diary ->
            val theatre = Theatre(diary)
            Explore.Calls { theatre.state() }
                .steps("Guest 1") { if (theatre.buy(1)) 4 else 0 }
                .steps("Guest 2") { if (theatre.buy(2)) 4 else 0 }
                .call("Clock") { theatre.timeIsUp() }
        }
    }
}
