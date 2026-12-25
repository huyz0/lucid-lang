import io.github.huyz0.qedo.Explore;
import io.github.huyz0.qedo.Tracer;
import java.util.Map;
import org.junit.jupiter.api.Test;

class PizzaTest {
  enum Order { Unknown, Waiting, InOven, Cancelled }

  /** Knows about one order. */
  static class Kitchen {
    Order order = Order.Unknown;
    final Tracer diary;

    Kitchen(Tracer diary) {
      this.diary = diary;
    }

    void orderArrives() {
      diary.checkpoint(1); // The others may come in here.
      synchronized (this) {
        if (order == Order.Unknown) {
          order = Order.Waiting;
        }
        log("order_arrives");
      }
    }

    void cancelArrives() {
      diary.checkpoint(2);
      synchronized (this) {
        if (order != Order.InOven) {
          order = Order.Cancelled;
        }
        log("cancel_arrives");
      }
    }

    boolean bake() {
      diary.checkpoint(3);
      synchronized (this) {
        if (order != Order.Waiting) return false;
        order = Order.InOven;
        log("bake");
        return true;
      }
    }

    void log(String step) {
      diary.step(step).set("order", order).emit();
    }
  }

  @Test
  void pizzaOrder() {
    Explore.explore("pizza-order.qed", diary -> {
      var kitchen = new Kitchen(diary);
      return new Explore.Calls(() -> Map.of("order", kitchen.order))
          .call("Order", () -> { kitchen.orderArrives(); return true; })
          .call("Cancel", () -> { kitchen.cancelArrives(); return true; })
          .call("Cook", () -> kitchen.bake());
    });
  }
}
