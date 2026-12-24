import io.github.huyz0.qedo.Explore;
import io.github.huyz0.qedo.Tracer;
import java.util.Map;
import org.junit.jupiter.api.Test;

class RaceTest {
  static class SharedJar {
    int cookies = 3;
    int eaten = 0;
    final Tracer diary;

    SharedJar(Tracer diary) {
      this.diary = diary;
    }

    boolean take(int kid) {
      diary.checkpoint(kid); // Somebody else may come in here.
      synchronized (this) {
        int seen = cookies;
        if (seen == 0) return false;
        cookies = seen - 1;
        eaten++;
        diary.step("take").actor("Kid", kid).set("cookies", cookies).set("eaten", eaten).emit();
        return true;
      }
    }
  }

  @Test
  void twoKidsAtOnce() {
    Explore.explore("cookie-jar.qed", diary -> {
      var jar = new SharedJar(diary);
      return new Explore.Calls(() -> Map.of("cookies", jar.cookies, "eaten", jar.eaten))
          .call("Kid 1", () -> jar.take(1))
          .call("Kid 2", () -> jar.take(2));
    });
  }
}
