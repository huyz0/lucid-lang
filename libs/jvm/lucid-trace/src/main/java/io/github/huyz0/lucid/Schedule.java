package io.github.huyz0.lucid;

import java.util.Arrays;
import java.util.concurrent.*;
import java.util.function.Function;
import java.util.function.IntPredicate;

/** Runs real actions in a resumable order from lucid schedules. */
public final class Schedule {
  private Schedule() {}

  private record Signal(int actor, boolean done, Throwable error) {}

  /** Build one shared instance with the supplied tracer and return its action. */
  public static String replay(String token, Function<Tracer, IntPredicate> make) {
    if (!token.matches("[1-9][0-9]*(,[1-9][0-9]*)*")) throw new IllegalArgumentException(token);
    int[] ids = Arrays.stream(token.split(",", -1)).mapToInt(Integer::parseInt).toArray();
    int n = Arrays.stream(ids).max().orElseThrow();
    if (n > ids.length || ids.length > 256) throw new IllegalArgumentException(token);
    Semaphore[] gates = new Semaphore[n + 1];
    int[] remaining = new int[n + 1];
    for (int id : ids) {
      remaining[id]++;
    }
    for (int id = 1; id <= n; id++) {
      if (remaining[id] == 0) throw new IllegalArgumentException(token);
      gates[id] = new Semaphore(0);
    }

    var events = new LinkedBlockingQueue<Signal>();
    var log = Sinks.memory();
    var action = make.apply(new Tracer(log, token, id -> {
      events.add(new Signal(id, false, null));
      await(gates[id]);
    }));
    var pool = Executors.newFixedThreadPool(n, task -> {
      Thread thread = new Thread(task, "lucid-actor");
      thread.setDaemon(true);
      return thread;
    });
    try {
      for (int i = 1; i <= n; i++) {
        int id = i;
        pool.submit(() -> {
          try {
            await(gates[id]);
            if (!action.test(id)) throw new IllegalStateException("action refused");
            events.add(new Signal(id, true, null));
          } catch (Throwable error) {
            events.add(new Signal(id, true, error));
          }
        });
      }
      for (int id : ids) {
        gates[id].release();
        Signal signal = events.poll(10, TimeUnit.SECONDS);
        if (signal == null) throw new IllegalStateException("schedule " + token + " timed out at actor " + id);
        if (signal.error() != null) throw new IllegalStateException("schedule " + token + " failed at actor " + id, signal.error());
        if (signal.actor() != id || signal.done() != (--remaining[id] == 0)) {
          throw new IllegalStateException("schedule " + token + " diverged at actor " + id);
        }
      }
      return log.lines();
    } catch (InterruptedException e) {
      Thread.currentThread().interrupt();
      throw new IllegalStateException(token, e);
    } finally {
      pool.shutdownNow();
    }
  }

  private static void await(Semaphore gate) {
    try {
      gate.acquire();
    } catch (InterruptedException e) {
      Thread.currentThread().interrupt();
      throw new IllegalStateException(e);
    }
  }
}
