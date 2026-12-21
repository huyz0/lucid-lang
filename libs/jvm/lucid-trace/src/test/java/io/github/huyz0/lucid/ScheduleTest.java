package io.github.huyz0.lucid;

import static org.junit.jupiter.api.Assertions.*;
import java.util.List;
import java.util.concurrent.CopyOnWriteArrayList;
import org.junit.jupiter.api.Test;

class ScheduleTest {
  @Test
  void eachPermitRunsExactlyOneSegment() {
    var seen = new CopyOnWriteArrayList<Integer>();
    String log = Schedule.replay("2,1,1,2,1,2", tracer -> id -> {
      for (int i = 0; i < 2; i++) {
        seen.add(id);
        tracer.checkpoint(id);
      }
      seen.add(id);
      tracer.step("commit").actor("Worker", id).emit();
      return true;
    });
    assertEquals(List.of(2, 1, 1, 2, 1, 2), seen);
    assertEquals(2, log.lines().count());
    assertTrue(log.contains("\"run\":\"2,1,1,2,1,2\""));
    new Tracer(Sinks.memory()).checkpoint(1);
  }

  @Test
  void rejectsInvalidSchedulesAndUnexpectedResults() {
    for (String bad : List.of("", "0", "2", "0,1", "2,2", "1,", "bad", "1,".repeat(256) + "1")) {
      assertThrows(IllegalArgumentException.class, () -> Schedule.replay(bad, t -> id -> true));
    }
    var failure = assertThrows(IllegalStateException.class,
        () -> Schedule.replay("1", t -> id -> false));
    assertEquals("action refused", failure.getCause().getMessage());
    assertThrows(IllegalStateException.class, () -> Schedule.replay("1,1", t -> id -> true));
    assertThrows(IllegalStateException.class, () -> Schedule.replay("1", t -> id -> {
      t.checkpoint(id);
      return true;
    }));
    assertThrows(IllegalStateException.class, () -> Schedule.replay("1,2", t -> id -> {
      t.checkpoint(2);
      return true;
    }));
  }
}
