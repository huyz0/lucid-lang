import io.github.huyz0.qedo.Explore;
import io.github.huyz0.qedo.Tracer;
import java.util.Map;
import org.junit.jupiter.api.Test;

class PriceTest {
  /** Knows the versions of the price. A tag with 0 is missing. */
  static class Shelf {
    int book = 1;
    int tag = 0;
    final Tracer diary;

    Shelf(Tracer diary) {
      this.diary = diary;
    }

    /** Looks for a tag, and makes one if there is none. */
    int visit() {
      diary.checkpoint(1); // The owner may come in here.
      int seen;
      synchronized (this) {
        if (tag != 0) return 0;
        seen = book;
        log("look", "Visitor");
      }
      diary.checkpoint(1); // And here.
      write("fill", "Visitor", seen);
      return 2;
    }

    /** Changes the book first, and then the tag. */
    int newPrice() {
      diary.checkpoint(2); // The visitor may come in here.
      synchronized (this) {
        book = 2;
        log("save", "Owner");
      }
      diary.checkpoint(2); // And here.
      write("new_tag", "Owner", 2);
      return 2;
    }

    synchronized void write(String step, String actor, int version) {
      if (tag < version) {
        tag = version;
      }
      log(step, actor);
    }

    void log(String step, String actor) {
      diary.step(step).actor(actor).set("book", book).set("tag", tag).emit();
    }
  }

  @Test
  void oldPrice() {
    Explore.explore("old-price.qed", diary -> {
      var shelf = new Shelf(diary);
      return new Explore.Calls(() -> Map.of("book", shelf.book, "tag", shelf.tag))
          .steps("Visitor", () -> shelf.visit())
          .steps("Owner", () -> shelf.newPrice());
    });
  }
}
