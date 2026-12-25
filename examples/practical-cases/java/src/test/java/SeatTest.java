import io.github.huyz0.qedo.Explore;
import io.github.huyz0.qedo.Tracer;
import java.util.Map;
import java.util.Set;
import java.util.TreeSet;
import org.junit.jupiter.api.Test;

class SeatTest {
  /** One seat, and a bank that can hold money. Seat 0: nobody has it. */
  static class Theatre {
    int seat = 0;
    boolean sold = false;
    final Set<Integer> held = new TreeSet<>();
    final Set<Integer> paid = new TreeSet<>();
    final Tracer diary;

    Theatre(Tracer diary) {
      this.diary = diary;
    }

    /** Returns whether the guest got the seat. They may still lose it again. */
    boolean buy(int guest) {
      diary.checkpoint(guest); // The others may come in here.
      if (!takeSeat(guest)) return false;
      diary.checkpoint(guest); // And here, on the way to the bank.
      holdMoney(guest);
      diary.checkpoint(guest); // And here, on the way back.
      finish(guest);
      return true;
    }

    synchronized boolean takeSeat(int guest) {
      if (seat != 0) return false;
      seat = guest;
      log(diary.step("take_seat").actor("Guest", guest));
      return true;
    }

    synchronized void holdMoney(int guest) {
      held.add(guest);
      log(diary.step("hold_money").actor("Guest", guest));
    }

    synchronized void finish(int guest) {
      boolean mine = seat == guest;
      if (mine) sold = true;
      log(diary.step("sell").actor("Guest", guest));

      // Nobody can take a sold seat, so what we know stays true.
      held.remove(guest);
      if (mine) paid.add(guest);
      log(diary.step("settle").actor("Guest", guest));
    }

    boolean timeIsUp() {
      diary.checkpoint(3);
      synchronized (this) {
        if (seat == 0 || sold) return false;
        seat = 0;
        log(diary.step("time_is_up"));
        return true;
      }
    }

    void log(Tracer.Event entry) {
      entry.set("seat", seat).set("sold", sold).set("held", held).set("paid", paid).emit();
    }
  }

  @Test
  void oneSeat() {
    Explore.explore("one-seat.qed", diary -> {
      var theatre = new Theatre(diary);
      return new Explore.Calls(
              () -> Map.of(
                  "seat", theatre.seat, "sold", theatre.sold,
                  "held", theatre.held, "paid", theatre.paid))
          .steps("Guest 1", () -> theatre.buy(1) ? 4 : 0)
          .steps("Guest 2", () -> theatre.buy(2) ? 4 : 0)
          .call("Clock", () -> theatre.timeIsUp());
    });
  }
}
