import io.github.huyz0.qedo.Explore;
import io.github.huyz0.qedo.Tracer;
import java.util.Map;
import org.junit.jupiter.api.Test;

class ReportTest {
  /** Has the lock, and the report with the turn that wrote it. */
  static class Database {
    int turn = 0;
    boolean free = true;
    int report = 0;
    final Tracer diary;

    Database(Tracer diary) {
      this.diary = diary;
    }

    /** What one server does: it takes its turn, and writes the report. */
    int work(int server) {
      diary.checkpoint(server); // The others may come in here.
      int mine = takeLock(server);
      if (mine == 0) return 0;
      diary.checkpoint(server); // And here, while the server is slow.
      write(server, mine);
      return 2;
    }

    // Synchronized makes each step one step, like a transaction.
    synchronized int takeLock(int server) {
      if (!free) return 0;
      free = false;
      turn++;
      log(diary.step("take_lock").actor("Server", server));
      return turn;
    }

    synchronized void write(int server, int mine) {
      if (mine >= report) {
        report = mine;
      }
      if (mine == turn) {
        free = true;
      }
      log(diary.step("write").actor("Server", server));
    }

    boolean timeIsUp() {
      diary.checkpoint(3);
      synchronized (this) {
        if (free) return false;
        free = true;
        log(diary.step("time_is_up"));
        return true;
      }
    }

    void log(Tracer.Event entry) {
      entry.set("turn", turn).set("free", free).set("report", report).emit();
    }
  }

  @Test
  void dayReport() {
    Explore.explore("day-report.qed", diary -> {
      var database = new Database(diary);
      return new Explore.Calls(
              () -> Map.of(
                  "turn", database.turn, "free", database.free, "report", database.report))
          .steps("Server 1", () -> database.work(1))
          .steps("Server 2", () -> database.work(2))
          .call("Clock", () -> database.timeIsUp());
    });
  }
}
