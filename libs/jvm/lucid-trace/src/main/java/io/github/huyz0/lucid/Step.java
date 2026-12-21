package io.github.huyz0.lucid;

import java.util.Map;

/**
 * One step of a generated test, in the same form as a logged step event.
 *
 * @param init whether this is the initial state
 * @param step the step's name, or null for the initial state
 * @param actor the acting actor's name, or null for a top-level action
 * @param id the copy's number ({@link Long}) or key, or null for a single actor
 * @param state the whole state after the step, by variable name
 * @param refuse an attempted disabled action must return false without changing state
 * @param open the model allows other outcomes; the adapter should make the code take this one
 */
public record Step(boolean init, String step, String actor, Object id, Map<String, Object> state, boolean open, boolean refuse) {
  public Step(boolean init, String step, String actor, Object id, Map<String, Object> state, boolean open) {
    this(init, step, actor, id, state, open, false);
  }

  /** The acting copy as the model writes it: {@code Teller[1]}, {@code Server}, or null. */
  public String who() {
    if (actor == null) {
      return null;
    }
    if (id == null) {
      return actor;
    }
    return actor + "[" + (id instanceof String s ? s : Json.write(id)) + "]";
  }

  /** The copy's number for {@code count N} actors. */
  public int intId() {
    return id instanceof Number n ? n.intValue() : 0;
  }

  String describe() {
    String w = who();
    String name = step == null ? "" : step;
    return w == null ? name : w + " " + name;
  }
}
