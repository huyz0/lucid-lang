import io.github.huyz0.qedo.Explore;
import io.github.huyz0.qedo.Tracer;
import java.util.Map;
import org.junit.jupiter.api.Test;

class ClickTest {
  static class Bank {
    boolean paid = false;
    int charged = 0;
    final Tracer diary;

    Bank(Tracer diary) {
      this.diary = diary;
    }

    /** Takes the money for the robot, but only once. */
    boolean pay(int click) {
      diary.checkpoint(click); // Another click may come in here.
      synchronized (this) {
        boolean seen = paid;
        if (!seen) {
          paid = true;
          charged++;
        }
        diary.step("pay").actor("Click", click).set("paid", paid).set("charged", charged).emit();
        return true;
      }
    }
  }

  @Test
  void doubleClick() {
    Explore.explore("double-click.qed", diary -> {
      var bank = new Bank(diary);
      return new Explore.Calls(() -> Map.of("paid", bank.paid, "charged", bank.charged))
          .call("Click 1", () -> bank.pay(1))
          .call("Click 2", () -> bank.pay(2));
    });
  }
}
