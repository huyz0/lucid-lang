package io.github.huyz0.lucid;

import java.util.List;

/**
 * The results of running a test file.
 *
 * @param results one per test
 */
public record Report(List<Result> results) {
  /**
   * The outcome of one test.
   *
   * @param name the test's name
   * @param failure the first difference, or null if it passed
   */
  public record Result(String name, String failure) {}

  public boolean passed() {
    return results.stream().allMatch(r -> r.failure() == null);
  }

  /** "3 of 4 tests passed" and each failure on its own line. */
  public String summary() {
    long ok = results.stream().filter(r -> r.failure() == null).count();
    StringBuilder s = new StringBuilder(ok + " of " + results.size() + " tests passed\n");
    for (Result r : results) {
      if (r.failure() != null) {
        s.append("  ✗ ").append(r.name()).append(": ").append(r.failure()).append('\n');
      }
    }
    return s.toString();
  }

  /** Throws {@link AssertionError} with the summary unless every test passed. */
  public void assertPassed() {
    if (!passed()) {
      throw new AssertionError(summary());
    }
  }
}
