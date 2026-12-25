import io.github.huyz0.qedo.Explore
import io.github.huyz0.qedo.Tracer
import org.junit.jupiter.api.Test

class PhotoTest {
    /** A main database and its copy. Photo 0 is the old one, and 1 is the new one. */
    class Album(val diary: Tracer) {
        var main = 0
        var copy = 0
        var shown = 0

        /** Zoe saves her new photo, and then loads the page twice. */
        fun visit(): Int {
            diary.checkpoint(1) // The copy may catch up here.
            val saved = save()
            repeat(2) {
                diary.checkpoint(1) // And here.
                look(saved)
            }
            return 3
        }

        @Synchronized
        private fun save(): Int {
            main = 1
            log(diary.step("save").actor("Zoe"))
            return main
        }

        /** Reads from the copy if it is new enough. */
        @Synchronized
        private fun look(saved: Int) {
            shown = if (copy >= saved) copy else main
            log(diary.step("look").actor("Zoe"))
        }

        /** The copy gets what is in the main database. */
        fun catchUp() {
            diary.checkpoint(2)
            synchronized(this) {
                copy = main
                log(diary.step("catch_up"))
            }
        }

        private fun log(entry: Tracer.Event) {
            entry.set("main", main).set("copy", copy).set("shown", shown).emit()
        }
    }

    @Test
    fun newPhoto() {
        Explore.explore("photo-copy.qed") { diary ->
            val album = Album(diary)
            Explore.Calls { mapOf("main" to album.main, "copy" to album.copy, "shown" to album.shown) }
                .steps("Zoe") { album.visit() }
                .call("Copy") { album.catchUp(); true }
        }
    }
}
