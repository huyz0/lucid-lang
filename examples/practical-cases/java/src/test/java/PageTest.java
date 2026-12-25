import io.github.huyz0.qedo.Explore;
import io.github.huyz0.qedo.Tracer;
import java.util.Map;
import org.junit.jupiter.api.Test;

class PageTest {
  /** The text of the page is only a number here: how many changes are in it. */
  static class Page {
    int changes = 0;
    int version = 0;
    final Tracer diary;

    Page(Tracer diary) {
      this.diary = diary;
    }

    /** Opens the page, changes the text, and saves it. */
    int edit(int writer) {
      diary.checkpoint(writer); // The other one may come in here.
      int copy;
      int seen;
      synchronized (this) {
        copy = changes;
        seen = version;
        log("open", writer);
      }
      diary.checkpoint(writer); // And here.
      return save(writer, copy + 1, seen) ? 2 : 1;
    }

    synchronized boolean save(int writer, int text, int seen) {
      if (seen != version) return false;
      changes = text;
      version++;
      log("save", writer);
      return true;
    }

    void log(String step, int writer) {
      var entry = diary.step(step).actor("Writer", writer);
      entry.set("changes", changes).set("version", version).emit();
    }
  }

  @Test
  void sharedPage() {
    Explore.explore("shared-page.qed", diary -> {
      var page = new Page(diary);
      return new Explore.Calls(() -> Map.of("changes", page.changes, "version", page.version))
          .steps("Writer 1", () -> page.edit(1))
          .steps("Writer 2", () -> page.edit(2));
    });
  }
}
