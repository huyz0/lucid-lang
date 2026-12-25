import io.github.huyz0.qedo.Explore
import io.github.huyz0.qedo.Tracer
import org.junit.jupiter.api.Test

class ReportTest {
    /** Has the lock, and the report with the turn that wrote it. */
    class Database(val diary: Tracer) {
        var turn = 0
        var free = true
        var report = 0

        /** What one server does: it takes its turn, and writes the report. */
        fun work(server: Int): Int {
            diary.checkpoint(server) // The others may come in here.
            val mine = takeLock(server) ?: return 0
            diary.checkpoint(server) // And here, while the server is slow.
            write(server, mine)
            return 2
        }

        // Synchronized makes each step one step, like a transaction.
        @Synchronized
        private fun takeLock(server: Int): Int? {
            if (!free) return null
            free = false
            turn++
            log(diary.step("take_lock").actor("Server", server))
            return turn
        }

        @Synchronized
        private fun write(server: Int, mine: Int) {
            if (mine >= report) {
                report = mine
            }
            if (mine == turn) {
                free = true
            }
            log(diary.step("write").actor("Server", server))
        }

        fun timeIsUp(): Boolean {
            diary.checkpoint(3)
            synchronized(this) {
                if (free) return false
                free = true
                log(diary.step("time_is_up"))
                return true
            }
        }

        private fun log(entry: Tracer.Event) {
            entry.set("turn", turn).set("free", free).set("report", report).emit()
        }
    }

    @Test
    fun dayReport() {
        Explore.explore("day-report.qed") { diary ->
            val database = Database(diary)
            Explore.Calls {
                mapOf(
                    "turn" to database.turn,
                    "free" to database.free,
                    "report" to database.report,
                )
            }
                .steps("Server 1") { database.work(1) }
                .steps("Server 2") { database.work(2) }
                .call("Clock") { database.timeIsUp() }
        }
    }
}
