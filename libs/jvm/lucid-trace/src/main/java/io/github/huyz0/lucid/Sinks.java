package io.github.huyz0.lucid;

import java.io.IOException;
import java.util.ArrayList;
import java.util.List;

/** Ready-made sinks. */
public final class Sinks {
  private Sinks() {}

  /** Writes one {@code {"lucid": …}} record per line; write errors are ignored. */
  public static Sink jsonLines(Appendable out) {
    return json -> {
      synchronized (out) {
        try {
          out.append("{\"lucid\":").append(json).append("}\n");
        } catch (IOException e) {
          // A failed write must not stop the program being traced.
        }
      }
    };
  }

  /**
   * Writes through SLF4J 2 at level INFO with the message {@code lucid step} and the key-value
   * {@code lucid} holding the event's JSON. With a JSON encoder (logstash-logback-encoder, Log4j2
   * {@code JsonTemplateLayout}) the lines are JSON that {@code lucid verify} reads.
   */
  public static Sink slf4j(org.slf4j.Logger logger) {
    return json -> logger.atInfo().addKeyValue("lucid", json).log("lucid step");
  }

  /** Keeps events in memory, for tests. */
  public static Memory memory() {
    return new Memory();
  }

  /** A sink that keeps events in memory. */
  public static final class Memory implements Sink {
    private final List<String> events = new ArrayList<>();

    @Override
    public synchronized void emit(String eventJson) {
      events.add(eventJson);
    }

    /** The events written so far. */
    public synchronized List<String> events() {
      return List.copyOf(events);
    }

    /** The events as a log that {@code lucid verify} reads. */
    public synchronized String lines() {
      StringBuilder out = new StringBuilder();
      for (String e : events) {
        out.append("{\"lucid\":").append(e).append("}\n");
      }
      return out.toString();
    }
  }
}
