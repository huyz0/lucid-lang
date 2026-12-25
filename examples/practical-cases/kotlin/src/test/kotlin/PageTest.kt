import io.github.huyz0.qedo.Explore
import io.github.huyz0.qedo.Tracer
import org.junit.jupiter.api.Test

class PageTest {
    /** The text of the page is only a number here: how many changes are in it. */
    class Page(val diary: Tracer) {
        var changes = 0
        var version = 0

        /** Opens the page, changes the text, and saves it. */
        fun edit(writer: Int): Int {
            diary.checkpoint(writer) // The other one may come in here.
            val copy: Int
            val seen: Int
            synchronized(this) {
                copy = changes
                seen = version
                log("open", writer)
            }
            diary.checkpoint(writer) // And here.
            return if (save(writer, copy + 1, seen)) 2 else 1
        }

        @Synchronized
        fun save(writer: Int, text: Int, seen: Int): Boolean {
            if (seen != version) return false
            changes = text
            version++
            log("save", writer)
            return true
        }

        private fun log(step: String, writer: Int) {
            val entry = diary.step(step).actor("Writer", writer)
            entry.set("changes", changes).set("version", version).emit()
        }
    }

    @Test
    fun sharedPage() {
        Explore.explore("shared-page.qed") { diary ->
            val page = Page(diary)
            Explore.Calls { mapOf("changes" to page.changes, "version" to page.version) }
                .steps("Writer 1") { page.edit(1) }
                .steps("Writer 2") { page.edit(2) }
        }
    }
}
