import io.github.huyz0.qedo.Explore;
import io.github.huyz0.qedo.Tracer;
import java.util.Map;
import org.junit.jupiter.api.Test;

class PhotoTest {
  /** A main database and its copy. Photo 0 is the old one, and 1 is the new one. */
  static class Album {
    int main = 0;
    int copy = 0;
    int shown = 0;
    final Tracer diary;

    Album(Tracer diary) {
      this.diary = diary;
    }

    /** Zoe saves her new photo, and then loads the page twice. */
    int visit() {
      diary.checkpoint(1); // The copy may catch up here.
      int saved = save();
      for (int load = 0; load < 2; load++) {
        diary.checkpoint(1); // And here.
        look(saved);
      }
      return 3;
    }

    synchronized int save() {
      main = 1;
      log(diary.step("save").actor("Zoe"));
      return main;
    }

    /** Reads from the copy if it is new enough. */
    synchronized void look(int saved) {
      shown = copy >= saved ? copy : main;
      log(diary.step("look").actor("Zoe"));
    }

    /** The copy gets what is in the main database. */
    void catchUp() {
      diary.checkpoint(2);
      synchronized (this) {
        copy = main;
        log(diary.step("catch_up"));
      }
    }

    void log(Tracer.Event entry) {
      entry.set("main", main).set("copy", copy).set("shown", shown).emit();
    }
  }

  @Test
  void newPhoto() {
    Explore.explore("photo-copy.qed", diary -> {
      var album = new Album(diary);
      return new Explore.Calls(
              () -> Map.of("main", album.main, "copy", album.copy, "shown", album.shown))
          .steps("Zoe", () -> album.visit())
          .call("Copy", () -> { album.catchUp(); return true; });
    });
  }
}
