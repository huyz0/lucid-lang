import io.github.huyz0.qedo.Explore
import io.github.huyz0.qedo.Tracer
import org.junit.jupiter.api.Test

class PriceTest {
    /** Knows the versions of the price. A tag with 0 is missing. */
    class Shelf(val diary: Tracer) {
        var book = 1
        var tag = 0

        /** Looks for a tag, and makes one if there is none. */
        fun visit(): Int {
            diary.checkpoint(1) // The owner may come in here.
            val seen: Int
            synchronized(this) {
                if (tag != 0) return 0
                seen = book
                log("look", "Visitor")
            }
            diary.checkpoint(1) // And here.
            write("fill", "Visitor", seen)
            return 2
        }

        /** Changes the book first, and then the tag. */
        fun newPrice(): Int {
            diary.checkpoint(2) // The visitor may come in here.
            synchronized(this) {
                book = 2
                log("save", "Owner")
            }
            diary.checkpoint(2) // And here.
            write("new_tag", "Owner", 2)
            return 2
        }

        @Synchronized
        fun write(step: String, actor: String, version: Int) {
            if (tag < version) {
                tag = version
            }
            log(step, actor)
        }

        private fun log(step: String, actor: String) {
            diary.step(step).actor(actor).set("book", book).set("tag", tag).emit()
        }
    }

    @Test
    fun oldPrice() {
        Explore.explore("old-price.qed") { diary ->
            val shelf = Shelf(diary)
            Explore.Calls { mapOf("book" to shelf.book, "tag" to shelf.tag) }
                .steps("Visitor") { shelf.visit() }
                .steps("Owner") { shelf.newPrice() }
        }
    }
}
