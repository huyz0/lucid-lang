package io.github.huyz0.qedo;

import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.time.Duration;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collections;
import java.util.Comparator;
import java.util.HashMap;
import java.util.HashSet;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Random;
import java.util.Set;
import java.util.TreeMap;
import java.util.concurrent.BlockingQueue;
import java.util.concurrent.LinkedBlockingQueue;
import java.util.concurrent.Semaphore;
import java.util.concurrent.TimeUnit;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

/**
 * Looks for a race: runs calls that happen at the same time in every order and checks each run
 * against a model.
 *
 * <pre>{@code
 * Explore.explore("bank.qed", tracer -> {
 *   Bank bank = new Bank(tracer); // logs its steps with the tracer
 *   return new Explore.Calls(() -> Map.of("alice", bank.alice(), "bob", bank.bob()))
 *       .call("Teller 1", () -> bank.transfer(1))
 *       .call("Teller 2", () -> bank.transfer(2));
 * });
 * }</pre>
 */
public final class Explore {
  /** How many checkpoints a call may reach. One that waits for another in a loop never stops. */
  static final int MAX_CHECKPOINTS = 100;

  private static final String NO_VALUES = "Without the values, a lost update would look right";
  private static final String MUST_REPEAT =
      "The code must do the same each time, so it cannot depend on clocks, random numbers or"
          + " threads of its own";

  private Explore() {}

  /** Makes new code that logs its steps with the tracer, and the calls on it. */
  @FunctionalInterface
  public interface NewCalls {
    Calls make(Tracer tracer) throws Exception;
  }

  /** Reads the variables of the model from the code. */
  @FunctionalInterface
  public interface State {
    Map<String, ?> read() throws Exception;
  }

  /** A call that takes one step of the model, or none if the code refuses it. */
  @FunctionalInterface
  public interface Call {
    boolean run() throws Exception;
  }

  /** A call that returns how many steps of the model it took. */
  @FunctionalInterface
  public interface Steps {
    int run() throws Exception;
  }

  /** The calls that happen at the same time, on one fresh copy of the code under test. */
  public static final class Calls {
    private final State state;
    private final List<String> names = new ArrayList<>();
    private final List<Steps> runs = new ArrayList<>();

    /**
     * {@code state} returns every variable of the model by name. It is read before the first call
     * and after the last one. A variable that it leaves out is checked only where a step logs it.
     */
    public Calls(State state) {
      this.state = state;
    }

    /**
     * Adds a call, which runs in a thread of its own. It returns whether it took its step, and must
     * have logged it. A failure says the name, such as "Teller 1".
     */
    public Calls call(String name, Call run) {
      return steps(name, () -> run.run() ? 1 : 0);
    }

    /** Adds a call that returns how many steps it took. It must have logged that many. */
    public Calls steps(String name, Steps run) {
      names.add(name);
      runs.add(run);
      return this;
    }
  }

  /** Changes how {@link Explore} works. New options try every order. */
  public static final class Options {
    private int max = 1000;
    private Integer sample;
    private long seed;
    private String only;
    private Duration timeout = Duration.ofSeconds(10);
    private String model;

    /** How many orders to try at most: 1000. More are a failure, unless {@link #sample} is set. */
    public Options max(int max) {
      this.max = max;
      return this;
    }

    /** Tries this many random orders instead of all. */
    public Options sample(int sample) {
      this.sample = sample;
      return this;
    }

    /** Changes which orders {@link #sample} draws. */
    public Options seed(long seed) {
      this.seed = seed;
      return this;
    }

    /** Tries a single order, as a failure names it: {@code "1,2,2,1"}. */
    public Options only(String only) {
      this.only = only;
      return this;
    }

    /**
     * How long a call may take between two checkpoints, and how long the state may take: 10
     * seconds.
     */
    public Options timeout(Duration timeout) {
      this.timeout = timeout;
      return this;
    }

    /** Names the model, if the file has several. */
    public Options model(String model) {
      this.model = model;
      return this;
    }
  }

  /** {@link #explore(String, Options, NewCalls)} with every order. */
  public static void explore(String model, NewCalls newCalls) {
    explore(model, new Options(), newCalls);
  }

  /**
   * Runs the calls in every order that their checkpoints allow, each time on new code, and checks
   * with {@code qedo verify} that every run follows the model. Prints a summary.
   *
   * <p>The code logs its steps with the tracer it is given, and calls {@link Tracer#checkpoint}
   * where another thread may come in between, outside any lock. Only one call runs at a time, up to
   * its next checkpoint. The code must do the same each time: it cannot depend on clocks, random
   * numbers or anything that outlives one order, such as a static field. A call must not wait for
   * something that only another call does, and threads that the code starts itself must not reach a
   * checkpoint.
   *
   * <p>Since only one call runs at a time, it cannot find a data race, such as a missing {@code
   * volatile}. Test for those with a tool such as jcstress.
   *
   * <p>It needs the {@code qedo} command: the one that the environment variable {@code QEDO} names,
   * or {@code qedo} on the {@code PATH}.
   *
   * @throws AssertionError with one of the orders that do not follow the model, or why the orders
   *     could not be checked
   */
  public static void explore(String model, Options options, NewCalls newCalls) {
    String named = System.getenv("QEDO");
    String qedo = named == null || named.isEmpty() ? "qedo" : named;
    try {
      // Not returned: JUnit skips a test that returns something, which a
      // Kotlin test of one expression would do.
      String summary = check(newCalls, options, log -> verify(qedo, model, options.model, log));
      // The name, since tests that run at the same time print into each other.
      System.out.println("explore " + model + ": " + summary);
    } catch (Problem why) {
      throw new AssertionError("explore: " + why.getMessage(), why.getCause());
    }
  }

  /** Why the orders could not be checked, or which do not follow the model. */
  static final class Problem extends Exception {
    private static final long serialVersionUID = 1;

    Problem(String message) {
      this(message, null);
    }

    Problem(String message, Throwable cause) {
      super(message, cause);
    }
  }

  /** What a check of a log found: the text of the result, and the names of the runs that fail. */
  record Verdict(String text, List<String> failed) {}

  /** Checks a log. */
  interface Verifier {
    Verdict verify(String log) throws Problem;
  }

  /** What happened in one order. */
  private static final class OrderRun {
    /** The calls that were let on, one after the other, from 0. */
    final List<Integer> order = new ArrayList<>();

    /** The calls that could have been let on at each place. */
    final List<List<Integer>> live = new ArrayList<>();

    final List<String> names;

    /** How many steps each call took. */
    final int[] steps;

    String log;

    OrderRun(List<String> names) {
      this.names = names;
      this.steps = new int[names.size()];
    }

    String name() {
      return String.join(",", order.stream().map(call -> String.valueOf(call + 1)).toList());
    }

    /** How often another call goes on than before. */
    int switches() {
      int n = 0;
      for (int i = 1; i < order.size(); i++) {
        if (!order.get(i).equals(order.get(i - 1))) n++;
      }
      return n;
    }
  }

  static String check(NewCalls newCalls, Options options, Verifier verifier)
      throws Problem {
    boolean sampled = options.sample != null;
    if (options.max < 1 || (sampled && options.sample < 1)) {
      throw new Problem("max and sample must be at least 1");
    }
    if (options.timeout == null || options.timeout.isNegative() || options.timeout.isZero()) {
      throw new Problem("timeout must be longer than 0");
    }
    if (options.only != null && sampled) {
      throw new Problem("set only one of only and sample");
    }
    List<OrderRun> runs = new ArrayList<>();
    Problem stopped = null;
    boolean whole = false;
    try {
      whole = walk(newCalls, options, runs);
    } catch (Problem why) {
      if (runs.isEmpty()) throw why;
      stopped = why;
    }
    int calls = runs.get(0).names.size();
    int[] accepted = new int[calls];
    int checkpoints = 0;
    StringBuilder all = new StringBuilder();
    for (OrderRun run : runs) {
      for (int i = 0; i < calls; i++) {
        if (run.steps[i] > 0) accepted[i]++;
      }
      checkpoints += run.order.size() - calls;
      all.append(run.log);
    }
    List<String> failed = verifier.verify(all.toString()).failed();
    if (!failed.isEmpty()) {
      String why = describeFailure(runs, failed, verifier);
      if (stopped == null) throw new Problem(why);
      throw new Problem(
          why + "\nNo other orders were tried: " + stopped.getMessage(), stopped.getCause());
    }
    // Whatever could make a pass worthless is a failure.
    if (stopped != null) throw stopped;
    if (!whole) {
      throw new Problem(
          ("there are more than %1$d orders; the first %1$d follow the model. Raise max, make"
              + " fewer calls, or set sample")
              .formatted(options.max));
    }
    if (Arrays.stream(accepted).allMatch(n -> n == 0)) {
      throw new Problem("the code refused every call in every order, so nothing was checked");
    }
    if (checkpoints == 0) {
      throw new Problem(
          "no call reached a checkpoint, so each ran as a whole and no race could show. Call"
              + " checkpoint where another thread may come in between");
    }
    return summary(runs, accepted, options);
  }

  private static String summary(List<OrderRun> runs, int[] accepted, Options options) {
    int calls = accepted.length;
    StringBuilder text = new StringBuilder();
    text.append("orders of %d calls that follow the model: %d".formatted(calls, runs.size()));
    if (options.sample != null) {
      text.append(
          ", from %d random draws, not all that are possible".formatted(options.sample));
    } else if (options.only != null) {
      text.append(", because only is set. The others were not tried");
    }
    int refused = runs.size() * calls - Arrays.stream(accepted).sum();
    for (int i = 0; i < calls; i++) {
      if (accepted[i] == 0) {
        text.append("; the code refused %s in every order".formatted(who(runs.get(0).names, i)));
      }
    }
    if (refused > 0) {
      text.append(
          "; the code refused %d of %d calls, and whether the model allows them was not checked"
              .formatted(refused, runs.size() * calls));
    }
    return text.toString();
  }

  /**
   * Tells about the order with the fewest switches between calls among those that fail: it is the
   * easiest to follow.
   */
  private static String describeFailure(
      List<OrderRun> runs, List<String> failed, Verifier verifier) throws Problem {
    int shown = 10;
    Set<String> fails = new HashSet<>(failed);
    // The first of those with the fewest.
    OrderRun best =
        runs.stream()
            .filter(run -> fails.contains(run.name()))
            .min(Comparator.comparingInt(OrderRun::switches))
            .orElseThrow(() -> new Problem("qedo verify named a run that is not in the log"));
    String order = best.name();
    StringBuilder text = new StringBuilder();
    text.append("%d of %d orders fail.\n".formatted(failed.size(), runs.size()));
    text.append(
        ("In the order %s, where each number is a call that runs up to its next checkpoint or its"
            + " end:\n")
            .formatted(order));
    for (int i = 0; i < best.names.size(); i++) {
      if (!best.names.get(i).isEmpty()) {
        text.append("  %d is %s\n".formatted(i + 1, best.names.get(i)));
      }
    }
    text.append(verifier.verify(best.log).text());
    text.append("To run only this order, set only(\"%s\").".formatted(order));
    List<String> others = failed.stream().filter(name -> !name.equals(order)).toList();
    if (!others.isEmpty()) {
      List<String> first = others.subList(0, Math.min(shown, others.size()));
      text.append("\nOther orders that fail: ").append(String.join("  ", first));
      if (others.size() > shown) {
        text.append("  and %d more".formatted(others.size() - shown));
      }
    }
    return text.toString();
  }

  /** Picks the call to let on among those that are live, from the lowest number. */
  private interface Chooser {
    int choose(int at, List<Integer> live) throws Problem;
  }

  /** Runs the orders that the options ask for and adds them. Returns whether all were tried. */
  private static boolean walk(
      NewCalls newCalls, Options options, List<OrderRun> runs) throws Problem {
    if (options.only != null) {
      List<Integer> order = parseOrder(options.only);
      OrderRun run =
          runOrder(
              newCalls,
              options.timeout,
              (at, live) -> {
                if (at < order.size() && live.contains(order.get(at))) return order.get(at);
                throw new Problem("the calls cannot run in the order " + options.only);
              });
      if (run.order.size() != order.size()) {
        throw new Problem("the calls ended before the order " + options.only + " did");
      }
      runs.add(run);
      return true;
    }
    if (options.sample != null) {
      Random draw = new Random(options.seed);
      Map<String, String> seen = new HashMap<>();
      for (int i = 0; i < options.sample; i++) {
        OrderRun run =
            runOrder(
                newCalls, options.timeout, (at, live) -> live.get(draw.nextInt(live.size())));
        String log = withSortedLists(run.log);
        String before = seen.putIfAbsent(run.name(), log);
        if (before == null) {
          runs.add(run);
        } else if (!before.equals(log)) {
          throw new Problem(
              "the order " + run.name() + " gave other events the second time. " + MUST_REPEAT);
        }
      }
      return true;
    }
    // Every order: take the first call that is live, and in the next run
    // another call at the last place that has one left to try.
    List<Integer> prefix = List.of();
    List<List<Integer>> known = List.of();
    while (runs.size() < options.max) {
      List<Integer> start = prefix;
      List<List<Integer>> expected = known;
      OrderRun run =
          runOrder(
              newCalls,
              options.timeout,
              (at, live) -> {
                if (at < expected.size() && !expected.get(at).equals(live)) {
                  throw new Problem(
                      "the same order of calls did not end or stop at the same places twice. "
                          + MUST_REPEAT);
                }
                return at < start.size() ? start.get(at) : live.get(0);
              });
      runs.add(run);
      int at = run.order.size() - 1;
      while (at >= 0 && isLast(run.live.get(at), run.order.get(at))) at--;
      if (at < 0) return true;
      List<Integer> live = run.live.get(at);
      prefix = new ArrayList<>(run.order.subList(0, at));
      prefix.add(live.get(live.indexOf(run.order.get(at)) + 1));
      known = run.live.subList(0, at + 1);
    }
    return false;
  }

  private static boolean isLast(List<Integer> live, Integer call) {
    return live.get(live.size() - 1).equals(call);
  }

  /** A log whose lists are in one order: a set may have been written in that of a hash table. */
  private static String withSortedLists(String log) {
    StringBuilder out = new StringBuilder();
    log.lines().forEach(line -> out.append(sorted(Json.parse(line))).append('\n'));
    return out.toString();
  }

  private static String sorted(Object value) {
    if (value instanceof List<?> list) {
      return Json.write(list.stream().map(item -> new Json.RawJson(sorted(item)))
          .sorted(Comparator.comparing(Json.RawJson::text)).toList());
    }
    if (value instanceof Map<?, ?> fields) {
      Map<Object, Object> out = new TreeMap<>();
      fields.forEach((name, field) -> out.put(name, new Json.RawJson(sorted(field))));
      return Json.write(out);
    }
    return Json.write(value);
  }

  private static List<Integer> parseOrder(String only) throws Problem {
    List<Integer> order = new ArrayList<>();
    for (String call : only.split(",", -1)) {
      if (!call.strip().matches("[1-9][0-9]{0,8}")) {
        throw new Problem("\"" + only + "\" is not an order of calls, such as \"1,2,2,1\"");
      }
      order.add(Integer.parseInt(call.strip()) - 1);
    }
    return order;
  }

  private static String who(List<String> names, int call) {
    String name = names.get(call);
    return "call " + (call + 1) + (name.isEmpty() ? "" : " (" + name + ")");
  }

  /** Why code of the user stopped. */
  private record Signal(boolean done, int steps, String problem, Throwable cause) {
    static final Signal CHECKPOINT = new Signal(false, 0, null, null);
  }

  /** Runs code of the user and tells how it ended. */
  private static Signal guard(Steps run) {
    try {
      return new Signal(true, run.run(), null, null);
    } catch (Throwable why) {
      return new Signal(false, 0, "threw " + describe(why), why);
    }
  }

  private static String describe(Throwable why) {
    try {
      return why.toString();
    } catch (RuntimeException e) {
      return why.getClass().getName();
    }
  }

  private static IllegalStateException interrupted(InterruptedException why) {
    Thread.currentThread().interrupt();
    return new IllegalStateException("interrupted while exploring", why);
  }

  private static Thread start(Runnable run) {
    Thread thread = new Thread(run, "qedo-explore");
    // Those of an order that is given up stay for ever.
    thread.setDaemon(true);
    thread.start();
    return thread;
  }

  /** Lets one call run at a time. */
  private static final class Conductor {
    /** The phases in which no call is running. */
    static final int BEFORE = -1;

    static final int AFTER = -2;

    /** The call that was let on last, or a phase. */
    private int running = BEFORE;

    /** Set when a thread that is not ours reached a checkpoint. */
    private boolean stray;

    /** The thread that reads the state. */
    private Thread reader;

    /** The thread of each call, and what lets it on. */
    private final List<Thread> threads = new ArrayList<>();

    private final List<Semaphore> gates = new ArrayList<>();
    final BlockingQueue<Signal> signals = new LinkedBlockingQueue<>();

    /**
     * Stops the call that is running. The number that the code gives is not needed: no other call
     * can be here.
     *
     * <p>When an order is given up, the calls that are stopped stay so for ever. Ending them with
     * an exception would run code of theirs that expects to go on, such as an {@code unlock}. Other
     * threads go on, since they may belong to a pool that is still needed.
     */
    void checkpoint() {
      Semaphore gate = null;
      synchronized (this) {
        if (running == BEFORE) return;
        Thread now = Thread.currentThread();
        if (now == reader) return;
        if (running >= 0 && now == threads.get(running)) {
          gate = gates.get(running);
        } else {
          stray = true;
        }
      }
      signals.add(Signal.CHECKPOINT);
      if (gate != null) gate.acquireUninterruptibly();
    }

    /** Begins a phase, and tells whether another thread reached a checkpoint until now. */
    synchronized boolean enter(int phase) {
      running = phase;
      return stray;
    }

    /** Starts the thread of the next call, which waits to be let on. */
    synchronized void add(Steps run) {
      Semaphore gate = new Semaphore(0);
      gates.add(gate);
      threads.add(
          start(
              () -> {
                gate.acquireUninterruptibly();
                signals.add(guard(run));
              }));
    }

    /** Lets a call run up to its next checkpoint or its end. */
    Signal let(int call, Duration timeout) {
      enter(call);
      gates.get(call).release();
      Signal signal = poll(signals, timeout);
      if (enter(call)) {
        return new Signal(false, 0, "is not alone: a thread that the code started reached a"
            + " checkpoint. Only the thread of the call itself may, and it must wait for those"
            + " that it starts", null);
      }
      if (signal == null) {
        return new Signal(false, 0, "did not go on within " + show(timeout) + ". It may wait for"
            + " a lock that another call holds at a checkpoint (move that checkpoint out of the"
            + " lock), for a lock that a call never released, or for something else that another"
            + " call does, which cannot be explored. If it is only slow, raise timeout", null);
      }
      return signal;
    }

    /**
     * Reads the state, which may wait for a lock that a call never released, and logs it with this
     * event.
     */
    void logState(State state, Tracer.Event event, Duration timeout) throws Problem {
      BlockingQueue<Signal> ended = new LinkedBlockingQueue<>();
      // As JSON, since the code may change what it returned. Filled before
      // the signal is added, and read only after it is taken.
      Map<String, Json.RawJson> values = new LinkedHashMap<>();
      Steps read =
          () -> {
            for (Map.Entry<String, ?> value : state.read().entrySet()) {
              values.put(value.getKey(), new Json.RawJson(Json.write(value.getValue())));
            }
            return 0;
          };
      synchronized (this) {
        reader = start(() -> ended.add(guard(read)));
      }
      Signal end = poll(ended, timeout);
      if (end == null) {
        throw new Problem("the state could not be read within " + show(timeout) + ". It may wait"
            + " for a lock that a call never released. If it is only slow, raise timeout");
      }
      if (end.problem() != null) {
        throw new Problem("reading the state " + end.problem(), end.cause());
      }
      if (values.isEmpty()) throw new Problem("the state has no variables. " + NO_VALUES);
      values.forEach(event::set);
      event.emit();
    }

    private static Signal poll(BlockingQueue<Signal> queue, Duration timeout) {
      try {
        boolean endless = timeout.compareTo(Duration.ofNanos(Long.MAX_VALUE)) > 0;
        long nanos = endless ? Long.MAX_VALUE : timeout.toNanos();
        return queue.poll(nanos, TimeUnit.NANOSECONDS);
      } catch (InterruptedException e) {
        throw interrupted(e);
      }
    }

    private static String show(Duration timeout) {
      return timeout.toMillis() + " ms";
    }
  }

  /** Makes new code and runs its calls, one at a time. */
  private static OrderRun runOrder(
      NewCalls newCalls, Duration timeout, Chooser chooser) throws Problem {
    Sinks.Memory log = Sinks.memory();
    Conductor conductor = new Conductor();
    Tracer tracer = new Tracer(log, null, id -> conductor.checkpoint());
    Calls calls;
    try {
      calls = newCalls.make(tracer);
    } catch (Throwable why) {
      throw new Problem("making the calls threw " + describe(why), why);
    }
    if (calls == null) throw new Problem("no calls were made");
    int count = calls.runs.size();
    if (count < 2) {
      throw new Problem("there must be two calls or more: a call on its own has no race");
    }
    conductor.logState(calls.state, tracer.init(), timeout);
    int total = log.events().size();
    if (total != 1) {
      throw new Problem("the code logged an event before its first call; explore logs the"
          + " initial and the final state itself");
    }
    calls.runs.forEach(conductor::add);

    OrderRun run = new OrderRun(calls.names);
    List<Integer> live = new ArrayList<>();
    for (int i = 0; i < count; i++) live.add(i);
    int[] logged = new int[count];
    int[] checkpoints = new int[count];
    while (!live.isEmpty()) {
      int call = chooser.choose(run.order.size(), live);
      run.live.add(List.copyOf(live));
      run.order.add(call);
      Signal signal = conductor.let(call, timeout);
      int now = log.events().size();
      logged[call] += now - total;
      total = now;
      String who = who(run.names, call);
      String wrong = "in the order " + run.name() + ", " + who + " ";
      if (signal.problem() != null) {
        throw new Problem(wrong + signal.problem(), signal.cause());
      }
      if (!signal.done()) {
        if (++checkpoints[call] > MAX_CHECKPOINTS) {
          throw new Problem(who + " reached more than " + MAX_CHECKPOINTS + " checkpoints. If it"
              + " waits for another call in a loop, it cannot be explored");
        }
        continue;
      }
      if (logged[call] != signal.steps()) {
        throw new Problem(
            "%stook %d step%s, but it logged %d"
                .formatted(wrong, signal.steps(), signal.steps() == 1 ? "" : "s", logged[call]));
      }
      live.remove(Integer.valueOf(call));
      run.steps[call] = signal.steps();
    }
    conductor.enter(Conductor.AFTER);
    String order = "in the order " + run.name() + ", ";
    try {
      conductor.logState(calls.state, tracer.end(), timeout);
    } catch (Problem why) {
      throw new Problem(order + why.getMessage(), why.getCause());
    }
    if (conductor.enter(Conductor.AFTER)) {
      throw new Problem(order + "a thread that the code started reached a checkpoint after the"
          + " calls had returned. A call must wait for the threads that it starts");
    }
    List<String> events = log.events();
    if (events.size() != total + 1) {
      throw new Problem(order + "an event was logged after the calls had returned. A call must"
          + " log its steps before it returns, and the state must log none");
    }
    run.log = named(events, run.name());
    return run;
  }

  /** Events as a log of the run with this name, which is known only when the run is over. */
  private static String named(List<String> events, String run) throws Problem {
    StringBuilder log = new StringBuilder();
    for (String event : events) {
      if (((Map<?, ?>) Json.parse(event)).containsKey("run")) {
        throw new Problem("an event has a run of its own. Log with the tracer that explore"
            + " gives, not with one from withRun");
      }
      String rest = event.substring(1);
      log.append("{\"qedo\":{\"run\":\"" + run + "\"," + rest + "}\n");
    }
    return log.toString();
  }

  private static final Pattern FAILED = Pattern.compile("^  ([✗?]) run \"([0-9,]+)\""
      + " ", Pattern.MULTILINE);

  /**
   * Checks a log with the {@code qedo} command. Runs that could not be checked (?) are named only
   * if no run is wrong (✗).
   */
  static Verdict verify(String qedo, String file, String model, String log) throws Problem {
    Path dir = null;
    try {
      dir = Files.createTempDirectory("qedo-explore");
      Path path = Files.writeString(dir.resolve("explore.log"), log);
      Path result = dir.resolve("result");
      Path mistakes = dir.resolve("mistakes");
      List<String> command =
          new ArrayList<>(List.of(qedo, "verify", "--complete", file, path.toString()));
      if (model != null) Collections.addAll(command, "--model", model);
      Process process;
      try {
        process =
            new ProcessBuilder(command)
                .redirectOutput(result.toFile())
                .redirectError(mistakes.toFile())
                .start();
      } catch (IOException why) {
        throw new Problem("the qedo command is needed to check the runs: put it on the PATH, or"
            + " name it in the environment variable QEDO", why);
      }
      process.getOutputStream().close();
      int code;
      try {
        code = process.waitFor();
      } catch (InterruptedException e) {
        process.destroy();
        throw interrupted(e);
      }
      // The file is gone when the text is read.
      String text = Files.readString(result).replace(path.toString(), "the log");
      List<String> wrong = new ArrayList<>();
      List<String> unknown = new ArrayList<>();
      Matcher run = FAILED.matcher(text);
      while (run.find()) {
        (run.group(1).equals("✗") ? wrong : unknown).add(run.group(2));
      }
      List<String> failed = wrong.isEmpty() ? unknown : wrong;
      if (code != (failed.isEmpty() ? 0 : 1)) {
        String why = Files.readString(mistakes).replace(path.toString(), "the log");
        String message = "%s verify could not check the runs (exit code %d): %s%s";
        throw new Problem(message.formatted(qedo, code, text, why));
      }
      return new Verdict(text, failed);
    } catch (IOException why) {
      throw new Problem("could not check the runs: " + why, why);
    } finally {
      delete(dir);
    }
  }

  private static void delete(Path dir) {
    if (dir == null) return;
    for (String name : List.of("explore.log", "result", "mistakes", "")) {
      // One that cannot be deleted is left to the system.
      dir.resolve(name).toFile().delete();
    }
  }
}
