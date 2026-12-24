package io.github.huyz0.qedo;

import java.util.LinkedHashMap;
import java.util.Map;
import java.util.concurrent.atomic.AtomicLong;

/**
 * Writes step events (§8.5 of the Qedo spec). Emit one where the code takes a step the model
 * describes, while still holding any lock that protects the state it reports, so events come out
 * in the order the steps happened. Safe to share between threads.
 *
 * <pre>{@code
 * tracer.step("transfer").actor("Teller", 1).set("alice", 20).set("bob", 10).emit();
 * }</pre>
 */
public final class Tracer {
  private final Sink sink;
  private final String run;
  private final java.util.function.IntConsumer checkpoint;
  private final AtomicLong seq = new AtomicLong();

  public Tracer(Sink sink) {
    this(sink, null, null);
  }

  Tracer(Sink sink, String run, java.util.function.IntConsumer checkpoint) {
    this.checkpoint = checkpoint;
    this.sink = sink;
    this.run = run;
  }

  /**
   * A tracer that marks every event with a run name, so one log can hold several runs. It counts on
   * its own: make one per run and share it.
   */
  public Tracer withRun(String run) {
    return new Tracer(sink, run, checkpoint);
  }

  /**
   * Lets another call come in between under {@link Explore} and {@link Schedule}. With other tracers
   * it does nothing. {@code Schedule} needs the number of the call as {@code actor}. {@code Explore}
   * ignores it, so any number will do.
   */
  public void checkpoint(int actor) {
    if (checkpoint != null) checkpoint.accept(actor);
  }

  /** An event for step {@code name}: an action, a process step's label or a handler. */
  public Event step(String name) {
    Event e = new Event(this);
    e.fields.put("step", name);
    return e;
  }

  /** An event giving the initial state. */
  public Event init() {
    Event e = new Event(this);
    e.fields.put("init", true);
    return e;
  }

  /** An event giving the final state. Emit it once all threads of the run are done. */
  public Event end() {
    Event e = new Event(this);
    e.fields.put("end", true);
    return e;
  }

  /** A step event being built; {@link #emit} writes it. */
  public static final class Event {
    private final Tracer tracer;
    final Map<String, Object> fields = new LinkedHashMap<>();
    private final Map<String, Object> state = new LinkedHashMap<>();

    private Event(Tracer tracer) {
      this.tracer = tracer;
    }

    /**
     * The actor copy taking the step: {@code actor("Teller", 1)} is {@code Teller[1]}. The id is the
     * copy's number, or its key for {@code actor A in S}.
     */
    public Event actor(String name, Object id) {
      fields.put("actor", name);
      fields.put("id", new Json.RawJson(Json.write(id)));
      return this;
    }

    /** A single actor (declared without {@code count} or {@code in}). */
    public Event actor(String name) {
      fields.put("actor", name);
      return this;
    }

    /** A variable's value right after the step, by its model name. */
    public Event set(String name, Object value) {
      state.put(name, new Json.RawJson(Json.write(value)));
      return this;
    }

    /**
     * The event as JSON, without writing it. It takes the next {@code seq}, so {@code qedo verify}
     * sees a number left out unless you write it yourself.
     */
    public String toJson() {
      Map<String, Object> out = new LinkedHashMap<>(fields);
      if (!state.isEmpty()) {
        out.put("state", state);
      }
      if (tracer.run != null) {
        out.put("run", tracer.run);
      }
      out.put("seq", tracer.seq.getAndIncrement());
      return Json.write(out);
    }

    /** Writes the event. */
    public void emit() {
      tracer.sink.emit(toJson());
    }
  }
}
