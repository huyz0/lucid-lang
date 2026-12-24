package io.github.huyz0.qedo;

import static org.junit.jupiter.api.Assertions.*;
import static org.junit.jupiter.api.Assumptions.assumeFalse;
import static org.junit.jupiter.api.Assumptions.assumeTrue;

import io.github.huyz0.qedo.Explore.Calls;
import io.github.huyz0.qedo.Explore.NewCalls;
import io.github.huyz0.qedo.Explore.Options;
import io.github.huyz0.qedo.Explore.Problem;
import io.github.huyz0.qedo.Explore.Steps;
import io.github.huyz0.qedo.Explore.Verdict;
import java.io.ByteArrayOutputStream;
import java.io.PrintStream;
import java.nio.file.Files;
import java.nio.file.Path;
import java.time.Duration;
import java.time.temporal.ChronoUnit;
import java.util.ArrayList;
import java.util.Collections;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.concurrent.CountDownLatch;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.atomic.AtomicInteger;
import java.util.concurrent.locks.ReentrantLock;
import java.util.function.Function;
import java.util.function.IntFunction;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.Timeout;
import org.junit.jupiter.api.io.TempDir;

@Timeout(60)
class ExploreTest {
  private static final Explore.Verifier FINE = fails();
  private static final String BANK = "../../../examples/bank.qed";

  private static Explore.Verifier fails(String... names) {
    return log -> new Verdict("report\n", List.of(names));
  }

  /** Calls on code whose state does not matter. */
  private static Calls calls() {
    return new Calls(() -> Map.of("x", 1));
  }

  /** Logs so many steps, reaches a checkpoint and says that it took {@code says}. */
  private static Steps logs(Tracer tracer, int n, int says) {
    return () -> {
      for (int i = 0; i < n; i++) tracer.step("s").emit();
      tracer.checkpoint(0);
      return says;
    };
  }

  private static NewCalls two(int n, int says) {
    return t -> calls().steps("a", logs(t, n, says)).steps("a", logs(t, n, says));
  }

  /** Calls of which the first is the interesting one, and the other is refused. */
  private static NewCalls first(Function<Tracer, Steps> run) {
    return t -> calls().steps("", run.apply(t)).call("", () -> false);
  }

  private static Options within(long ms) {
    return new Options().timeout(Duration.ofMillis(ms));
  }

  private static Problem refuses(NewCalls calls, Options options, String start) {
    Problem why = assertThrows(Problem.class, () -> Explore.check(calls, options, FINE));
    assertTrue(why.getMessage().startsWith(start), why.getMessage());
    return why;
  }

  private static Problem refuses(NewCalls calls, String start) {
    return refuses(calls, new Options(), start);
  }

  /** A test that cannot tell anything fails. */
  @Test
  void needsSomethingToCheck() throws Exception {
    var ok = two(1, 1);
    refuses(ok, new Options().max(0), "max and sample must be at least 1");
    refuses(ok, new Options().sample(0), "max and sample must be at least 1");
    refuses(ok, new Options().sample(1).only("1,1,2,2"), "set only one of only and sample");
    for (String bad : List.of("1,x", "0,1", "1,", "", "99999999999")) {
      refuses(ok, new Options().only(bad), "\"" + bad + "\" is not an order of calls");
    }
    refuses(ok, new Options().only("1,1,1,2,2"), "the calls cannot run in the order 1,1,1,2,2");
    refuses(ok, new Options().only("1,1,2"), "the calls cannot run in the order 1,1,2");
    refuses(ok, new Options().only("1,1,2,2,1"), "the calls ended before the order 1,1,2,2,1 did");
    refuses(ok, new Options().max(5), "there are more than 5 orders; the first 5 follow the model");

    refuses(two(0, 1), "in the order 1,1, call 1 (a) took 1 step, but it logged 0");
    refuses(two(3, 2), "in the order 1,1, call 1 (a) took 2 steps, but it logged 3");
    refuses(two(1, 0), "in the order 1,1, call 1 (a) took 0 steps, but it logged 1");
    refuses(two(0, 0), "the code refused every call in every order");
    refuses(first(t -> () -> {
      t.step("s").emit();
      return 1;
    }), "no call reached a checkpoint");

    for (Duration bad : new Duration[] {null, Duration.ZERO, Duration.ofMillis(-1)}) {
      refuses(ok, new Options().timeout(bad), "timeout must be longer than 0");
    }
    Explore.check(ok, new Options().timeout(ChronoUnit.FOREVER.getDuration()), FINE);

    refuses(t -> null, "no calls were made");
    refuses(t -> calls(), "there must be two calls or more");
    refuses(t -> calls().steps("", logs(t, 1, 1)), "there must be two calls or more");
    refuses(t -> {
      t.init().emit();
      return two(1, 1).make(t);
    }, "the code logged an event before its first call");
    refuses(t -> two(1, 1).make(t.withRun("mine")), "an event has a run of its own");
    refuses(first(t -> reaches(t, Explore.MAX_CHECKPOINTS + 1)),
        "call 1 reached more than 100 checkpoints. If it waits for another call in a loop");
    Explore.check(first(t -> reaches(t, Explore.MAX_CHECKPOINTS)), new Options(), FINE);

    var none = new Problem("no command");
    Explore.Verifier broken = log -> {
      throw none;
    };
    assertSame(none, assertThrows(Problem.class, () -> Explore.check(ok, new Options(), broken)));
    assertThrows(Problem.class, () -> Explore.check(ok, new Options(), fails("7")));
  }

  private static Steps reaches(Tracer tracer, int checkpoints) {
    return () -> {
      for (int i = 0; i < checkpoints; i++) tracer.checkpoint(1);
      tracer.step("s").emit();
      return 1;
    };
  }

  @Test
  void tellsWhatACallThrew() {
    var ouch = new Exception("ouch");
    var why = refuses(t -> calls().steps("", logs(t, 1, 1)).call("b", () -> {
      throw ouch;
    }), "in the order 1,1,2, call 2 (b) threw java.lang.Exception: ouch");
    assertSame(ouch, why.getCause());
    refuses(first(t -> () -> {
      throw new StackOverflowError();
    }), "in the order 1, call 1 threw java.lang.StackOverflowError");
  }

  /** Also what is wrong with the exception itself. */
  @Test
  void tellsWhatItCanOfAnException() {
    class Odd extends RuntimeException {
      @Override
      public String getMessage() {
        throw new IllegalStateException();
      }
    }
    refuses(first(t -> () -> {
      throw new Odd();
    }), "in the order 1, call 1 threw " + Odd.class.getName());
    var made = new AtomicInteger();
    NewCalls calls = t -> {
      if (made.incrementAndGet() == 3) throw new Exception("port in use");
      return two(1, 1).make(t);
    };
    var why = assertThrows(Problem.class, () -> Explore.check(calls, new Options(), fails("1,2,1,2")));
    assertTrue(why.getMessage().startsWith("1 of 2 orders fail."), why.getMessage());
    assertTrue(why.getMessage().endsWith("\nNo other orders were tried: making the calls threw java.lang.Exception: port in use"), why.getMessage());
    assertEquals("port in use", why.getCause().getMessage());
  }

  @Test
  void needsTheValues() throws Exception {
    IntFunction<NewCalls> after = x -> t -> {
      var reads = new AtomicInteger();
      return new Calls(() -> {
        if (reads.getAndIncrement() == 0) return Map.of("x", 1);
        if (x == 1) t.step("late").emit();
        if (x == 2) throw new Exception("ouch");
        return x == 3 ? Map.of() : Map.of("x", 2);
      }).steps("", logs(t, 1, 1)).call("", () -> false);
    };
    Explore.check(after.apply(0), new Options(), FINE);
    refuses(after.apply(1), "in the order 1,1,2, an event was logged after the calls had returned");
    var why = refuses(after.apply(2), "in the order 1,1,2, reading the state threw java.lang.Exception: ouch");
    assertEquals("ouch", why.getCause().getMessage());
    refuses(after.apply(3), "in the order 1,1,2, the state has no variables. Without the values, a lost update would look right");
    refuses(t -> new Calls(Map::of).call("", () -> false).call("", () -> false), "the state has no variables");
  }

  /** The state may use code that has checkpoints. */
  @Test
  void readsTheStateThroughACheckpoint() throws Exception {
    Explore.check(t -> new Calls(() -> {
      t.checkpoint(1);
      return Map.of("x", 1);
    }).steps("", logs(t, 1, 1)).steps("", logs(t, 1, 1)), new Options(), FINE);
  }

  @Test
  void seesALockAroundACheckpoint() {
    long start = System.nanoTime();
    refuses(t -> {
      var lock = new Object();
      Explore.Call call = () -> {
        synchronized (lock) {
          t.checkpoint(1);
          t.step("s").emit();
          return true;
        }
      };
      return calls().call("", call).call("", call);
    }, within(50).only("1,2,1,2"), "in the order 1,2, call 2 did not go on within 50 ms. It may wait for a lock that another call holds at a checkpoint");
    long took = TimeUnit.NANOSECONDS.toMillis(System.nanoTime() - start);
    assertTrue(took >= 50 && took < 5000, "" + took);
  }

  /** A call that returns with the lock held leaves the state waiting. */
  @Test
  void seesAStateThatCannotBeRead() {
    refuses(t -> {
      var lock = new ReentrantLock();
      var reads = new AtomicInteger();
      return new Calls(() -> {
        if (reads.getAndIncrement() > 0) lock.lock();
        return Map.of("x", 1);
      }).call("", () -> false).call("", () -> {
        lock.lock();
        return false;
      });
    }, within(50), "in the order 1,2, the state could not be read within 50 ms. It may wait for a lock that a call never released");
  }

  /** When an order is given up, the calls that wait at a checkpoint do nothing more. */
  @Test
  void leavesStoppedCallsAlone() throws Exception {
    var wentOn = new CountDownLatch(1);
    refuses(t -> calls().call("", () -> {
      try {
        t.checkpoint(1);
        return false;
      } finally {
        wentOn.countDown();
      }
    }).call("", () -> {
      throw new Exception("ouch");
    }), new Options().only("1,2"), "in the order 1,2, call 2 threw");
    assertFalse(wentOn.await(50, TimeUnit.MILLISECONDS));
  }

  private static Thread reach(Tracer tracer) {
    var thread = new Thread(() -> tracer.checkpoint(1));
    thread.setDaemon(true);
    thread.start();
    return thread;
  }

  /**
   * Threads that the code starts itself cannot be put in order. They are refused, wherever they
   * reach a checkpoint, and nothing hangs.
   */
  @Test
  void refusesOtherThreads() throws Exception {
    var others = Collections.synchronizedList(new ArrayList<Thread>());
    List<NewCalls> strays = List.of(
        first(t -> () -> {
          var other = reach(t);
          reach(t).join();
          other.join();
          return 0;
        }),
        first(t -> () -> {
          others.add(reach(t));
          t.checkpoint(1);
          Thread.sleep(1000);
          return 0;
        }),
        t -> {
          var opened = new CountDownLatch(1);
          return calls().call("", () -> {
            var thread = new Thread(() -> {
              try {
                opened.await();
              } catch (InterruptedException e) {
                return;
              }
              t.checkpoint(1);
            });
            thread.setDaemon(true);
            thread.start();
            others.add(thread);
            return false;
          }).call("", () -> {
            opened.countDown();
            Thread.sleep(1000);
            return false;
          });
        });
    for (var stray : strays) {
      var why = refuses(stray, within(30_000), "in the order 1");
      assertTrue(why.getMessage().contains(" is not alone: a thread that the code started reached a checkpoint"), why.getMessage());
    }
    // They may belong to a pool, so they are let go.
    for (var other : others) other.join();
  }

  /** A thread that outlives the last call is seen while the state is read. */
  @Test
  void refusesAThreadLeftBehind() {
    refuses(t -> {
      var reads = new AtomicInteger();
      return new Calls(() -> {
        if (reads.getAndIncrement() > 0) reach(t).join();
        return Map.of("x", 1);
      }).call("", () -> false).call("", () -> false);
    }, "in the order 1,2, a thread that the code started reached a checkpoint after the calls had returned");
  }

  /** What the orders before found is told, also when a later one stops. */
  @Test
  void tellsWhatItFoundBefore() {
    NewCalls calls = t -> {
      var stopped = new AtomicInteger();
      return calls().call("", () -> {
        t.checkpoint(1);
        if (stopped.get() > 0) throw new Exception("ouch");
        t.step("s").emit();
        return true;
      }).call("", () -> {
        stopped.set(1);
        t.step("s").emit();
        return true;
      });
    };
    var why = assertThrows(Problem.class, () -> Explore.check(calls, new Options(), fails("1,1,2")));
    assertEquals("""
        1 of 1 orders fail.
        In the order 1,1,2, where each number is a call that runs up to its next checkpoint or its end:
        report
        To run only this order, set only("1,1,2").
        No other orders were tried: in the order 1,2,1, call 1 threw java.lang.Exception: ouch""", why.getMessage());
    assertEquals("ouch", why.getCause().getMessage());
    refuses(calls, "in the order 1,2,1, call 1 threw java.lang.Exception: ouch");
  }

  /** The orders of calls that take different ways, one of them only after another call. */
  @Test
  void triesEveryOrder() throws Exception {
    var logs = new ArrayList<String>();
    String summary = Explore.check(t -> {
      var opened = new AtomicInteger();
      return calls().steps("", () -> {
        t.checkpoint(7);
        opened.set(1);
        t.step("open").set("big", new java.math.BigInteger("123456789012345678901")).emit();
        t.step("prop").emit();
        return 2;
      }).call("", () -> {
        if (opened.get() == 0) return false;
        t.checkpoint(7);
        t.step("enter").emit();
        return true;
      });
    }, new Options(), log -> {
      logs.add(log);
      return FINE.verify(log);
    });
    assertEquals("orders of 2 calls that follow the model: 3; the code refused 2 of 6 calls, and whether the model allows them was not checked", summary);
    String start = """
        {"qedo":{"run":"1,1,2,2","init":true,"state":{"x":1},"seq":0}}
        {"qedo":{"run":"1,1,2,2","step":"open","state":{"big":123456789012345678901},"seq":1}}
        {"qedo":{"run":"1,1,2,2","step":"prop","seq":2}}
        {"qedo":{"run":"1,1,2,2","step":"enter","seq":3}}
        {"qedo":{"run":"1,1,2,2","end":true,"state":{"x":1},"seq":4}}
        {"qedo":{"run":"1,2,1","init":true,"state":{"x":1},"seq":0}}
        """;
    assertTrue(logs.get(0).startsWith(start), logs.get(0));
    var orders = logs.get(0).lines().map(line -> line.split("\"")[5]).distinct().toList();
    assertEquals(List.of("1,1,2,2", "1,2,1", "2,1,1"), orders);
  }

  @Test
  void countsWhatItRuns() throws Exception {
    var made = new AtomicInteger();
    // The last order, 2,1, has no checkpoint. The others do.
    NewCalls calls = t -> {
      made.incrementAndGet();
      var seen = new AtomicInteger();
      return calls().call("a", () -> {
        if (seen.get() == 0) t.checkpoint(1);
        t.step("a").emit();
        return true;
      }).call("", () -> {
        seen.set(1);
        t.step("b").emit();
        return true;
      });
    };
    String all = "orders of 2 calls that follow the model: 3";
    assertEquals(all, Explore.check(calls, new Options(), FINE));
    assertEquals(all + ", from 50 random draws, not all that are possible",
        Explore.check(calls, new Options().sample(50), FINE));
    assertEquals(53, made.get());
    assertEquals("orders of 2 calls that follow the model: 1, from 1 random draws, not all that are possible",
        Explore.check(two(1, 1), new Options().sample(1), FINE));
    assertEquals(all, Explore.check(calls, new Options().max(3), FINE));
    assertEquals("orders of 2 calls that follow the model: 1, because only is set. The others were not tried",
        Explore.check(calls, new Options().only("1, 2,1"), FINE));
    assertEquals(all + "; the code refused call 2 (b) in every order; the code refused 3 of 6 calls, and whether the model allows them was not checked",
        Explore.check(t -> calls().steps("a", logs(t, 1, 1)).call("b", () -> false), new Options(), FINE));

    // The simplest order is told first, then up to ten others.
    var failed = new ArrayList<>(List.of("1,2,1", "1,1,2", "2,1"));
    String why = failure(calls, failed);
    assertTrue(why.startsWith("3 of 3 orders fail.\nIn the order 1,1,2, where"), why);
    assertTrue(why.contains("its end:\n  1 is a\nreport\nTo run"), why);
    assertTrue(why.endsWith("Other orders that fail: 1,2,1  2,1"), why);
    failed.addAll(Collections.nCopies(8, "3"));
    why = failure(calls, failed);
    assertTrue(why.endsWith("  3"), why);
    failed.add("3");
    why = failure(calls, failed);
    assertTrue(why.endsWith("  3  and 1 more"), why);
  }

  private static String failure(NewCalls calls, List<String> failed) {
    var verifier = fails(failed.toArray(String[]::new));
    return assertThrows(Problem.class, () -> Explore.check(calls, new Options(), verifier)).getMessage();
  }

  @Test
  void drawsOtherOrdersWithAnotherSeed() throws Exception {
    var drawn = new ArrayList<String>();
    for (int seed : new int[] {1, 1, 2, 3, 4, 5}) {
      Explore.check(two(1, 1), new Options().sample(3).seed(seed), log -> {
        drawn.add(log);
        return FINE.verify(log);
      });
    }
    assertEquals(drawn.get(0), drawn.get(1));
    assertTrue(drawn.stream().distinct().count() > 1);
  }

  @Test
  void needsCodeThatRepeats() throws Exception {
    var round = new AtomicInteger();
    refuses(t -> calls().steps("", round.getAndIncrement() > 0 ? () -> 0 : logs(t, 1, 1))
        .steps("", logs(t, 1, 1)), "the same order of calls did not end or stop at the same places twice. The code must do the same each time");

    Function<List<Object>, NewCalls> with = values -> t -> {
      Object value = values.get(round.getAndIncrement() % 2);
      Explore.Call call = () -> {
        t.checkpoint(1);
        t.step("s").set("m", value).emit();
        return true;
      };
      return calls().call("", call).call("", call);
    };
    var draws = new Options().sample(50);
    for (List<Object> values : List.<List<Object>>of(List.of(1, 2), List.of(List.of(1), List.of(2)))) {
      var why = assertThrows(Problem.class, () -> Explore.check(with.apply(values), draws, FINE));
      assertTrue(why.getMessage().contains(" gave other events the second time. The code must do the same each time"), why.getMessage());
    }
    // A set may be written in any order.
    Explore.check(with.apply(List.of(List.of(List.of(1, 2), List.of(3)), List.of(List.of(3), List.of(2, 1)))), draws, FINE);
    // So may the keys of a map.
    var map = new LinkedHashMap<>(Map.of("a", 1));
    map.put("b", 2);
    var turned = new LinkedHashMap<>(Map.of("b", 2));
    turned.put("a", 1);
    Explore.check(with.apply(List.of(map, turned)), draws, FINE);
  }

  /** An answer that is not one is never a pass. */
  @Test
  void doubtsTheCommand(@TempDir Path dir) throws Exception {
    assumeFalse(System.getProperty("os.name").startsWith("Windows"));
    String wrong = "echo '  ✗ run \"1,2\" does not conform'; ";
    String unknown = "echo '  ? run \"2\" could not be checked'; ";
    assertEquals(List.of(), run(dir, "exit 0").failed());
    assertEquals(List.of(), run(dir, "echo '  ✓ run \"1\"'").failed());
    assertEquals(List.of("1,2"), run(dir, wrong + "exit 1").failed());
    assertEquals(List.of("2"), run(dir, unknown + "exit 1").failed());
    assertEquals(List.of("1,2"), run(dir, unknown + wrong + "exit 1").failed());
    for (String script : List.of(wrong + "exit 0", wrong + "exit 3", wrong + "kill -9 $$", "echo $6 $4 >&2; exit 1")) {
      var why = assertThrows(Problem.class, () -> run(dir, script)).getMessage();
      assertTrue(why.contains("verify could not check the runs (exit code "), why);
      if (script.contains("$6")) assertTrue(why.endsWith("(exit code 1): M the log\n"), why);
    }
    // The command reads the log, and its file is gone afterwards.
    assertEquals("verify --complete m.qed --model M\na log\nthe log\n",
        run(dir, "echo $1 $2 $3 $5 $6; cat \"$4\"; echo; echo \"$4\"").text());
    String folder = run(dir, "dirname \"$4\"").text().strip();
    assertTrue(folder.contains("qedo-explore") && Files.notExists(Path.of(folder)), folder);
    var none = assertThrows(Problem.class, () -> Explore.verify("/no/such/qedo", "m.qed", null, ""));
    assertTrue(none.getMessage().startsWith("the qedo command is needed to check the runs"));
    assertInstanceOf(java.io.IOException.class, none.getCause());
  }

  private static Verdict run(Path dir, String script) throws Exception {
    Path command = dir.resolve("qedo");
    Files.writeString(command, "#!/bin/sh\n" + script + "\n");
    assertTrue(command.toFile().setExecutable(true));
    return Explore.verify(command.toString(), "m.qed", "M", "a log");
  }

  @Test
  void stopsWhenItIsInterrupted(@TempDir Path dir) {
    Thread.currentThread().interrupt();
    assertThrows(IllegalStateException.class, () -> Explore.check(two(1, 1), new Options(), FINE));
    assertTrue(Thread.interrupted());
    // Also while it waits for the command.
    Thread.currentThread().interrupt();
    long began = System.nanoTime();
    assertThrows(IllegalStateException.class, () -> run(dir, "exec sleep 5"));
    assertTrue(Thread.interrupted());
    assertTrue(System.nanoTime() - began < 4e9);
  }

  /** Alice's and Bob's money. A transfer reads both, lets others in and writes what it read. */
  private static final class Bank {
    final Tracer tracer;
    final boolean safe;
    int alice = 30;
    int bob;

    Bank(Tracer tracer, boolean safe) {
      this.tracer = tracer;
      this.safe = safe;
    }

    synchronized Map<String, Integer> balances() {
      return Map.of("alice", alice, "bob", bob);
    }

    boolean transfer(int teller) {
      var read = balances();
      tracer.checkpoint(teller);
      synchronized (this) {
        if (safe) read = balances();
        if (read.get("alice") < 10) return false;
        alice = read.get("alice") - 10;
        bob = read.get("bob") + 10;
        tracer.step("transfer").actor("Teller", teller).set("alice", alice).set("bob", bob).emit();
        return true;
      }
    }

    static NewCalls tellers(boolean safe) {
      return tracer -> {
        var bank = new Bank(tracer, safe);
        return new Calls(bank::balances)
            .call("Teller 1", () -> bank.transfer(1))
            .call("Teller 2", () -> bank.transfer(2));
      };
    }
  }

  @Test
  void findsTheLostUpdateWithTheCommand() {
    assumeTrue(System.getenv("QEDO") != null, "set QEDO to run");
    var out = System.out;
    var printed = new ByteArrayOutputStream();
    System.setOut(new PrintStream(printed));
    try {
      Explore.explore(BANK, Bank.tellers(true));
    } finally {
      System.setOut(out);
    }
    assertEquals("explore " + BANK + ": orders of 2 calls that follow the model: 6", printed.toString().strip());
    var why = assertThrows(AssertionError.class, () -> Explore.explore(BANK, Bank.tellers(false))).getMessage();
    assertTrue(why.startsWith("""
        explore: 4 of 6 orders fail.
        In the order 1,2,2,1, where each number is a call that runs up to its next checkpoint or its end:
          1 is Teller 1
          2 is Teller 2
        Bank: 1 run checked, 1 failed
          ✗ run "1,2,2,1" does not conform at the log line 3: Teller[1] transfer
        """), why);
    assertTrue(why.endsWith("""
        the model has alice = 10, the log has 20; the model has bob = 20, the log has 10
        To run only this order, set only("1,2,2,1").
        Other orders that fail: 1,2,1,2  2,1,1,2  2,1,2,1"""), why);
    var broken = assertThrows(AssertionError.class,
        () -> Explore.explore("no-such.qed", new Options().model("M"), Bank.tellers(true)));
    assertTrue(broken.getMessage().contains("(exit code 2): no-such.qed: "), broken.getMessage());
  }
}
