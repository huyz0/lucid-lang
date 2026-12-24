// examples/desk.qed in Java: a class without methods for tests.
package desk;

import java.util.ArrayDeque;
import java.util.Deque;
import java.util.HashSet;
import java.util.List;
import java.util.Set;

// @qedo.model Help_desk Counter
// @qedo.field now helping
// @qedo.action join join
// @qedo.action call call
// @qedo.action finish finish
// @qedo.action close close
class Counter {
  private boolean open = true;
  private final Deque<Integer> line = new ArrayDeque<>();
  Integer helping;
  final Set<Integer> helped = new HashSet<>();

  /** Whether kids can still join. */
  boolean isOpen() {
    return open;
  }

  /** The kids in line, the next one first. */
  List<Integer> getLine() {
    return List.copyOf(line);
  }

  /** Puts a kid at the end of the line. */
  boolean join(int kid) {
    return open && !line.contains(kid) && line.add(kid);
  }

  /** Helps the first kid of the line. */
  boolean call() {
    if (helping != null || line.isEmpty()) {
      return false;
    }
    helping = line.remove();
    return true;
  }

  /** Says goodbye to the kid. */
  boolean finish() {
    if (helping == null) {
      return false;
    }
    helped.add(helping);
    helping = null;
    return true;
  }

  /** Lets nobody else join. */
  boolean close() {
    boolean was = open;
    open = false;
    return was;
  }

  /** Buggy: closed from the start. */
  static class Shut extends Counter {
    Shut() {
      close();
    }
  }
}
