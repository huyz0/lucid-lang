import io.github.huyz0.qedo.Explore
import io.github.huyz0.qedo.Tracer
import org.junit.jupiter.api.Test

class AdminTest {
    class Team(val diary: Tracer) {
        val admins = mutableSetOf(1, 2)

        /** Lets an admin leave, but never the last one. */
        fun leave(admin: Int): Boolean {
            diary.checkpoint(admin) // The other one may come in here.
            synchronized(this) {
                val enough = admins.size > 1
                if (!enough) return false
                admins.remove(admin)
                diary.step("leave").actor("Admin", admin).set("admins", admins).emit()
                return true
            }
        }
    }

    @Test
    fun lastAdmin() {
        Explore.explore("last-admin.qed") { diary ->
            val team = Team(diary)
            Explore.Calls { mapOf("admins" to team.admins) }
                .call("Admin 1") { team.leave(1) }
                .call("Admin 2") { team.leave(2) }
        }
    }
}
