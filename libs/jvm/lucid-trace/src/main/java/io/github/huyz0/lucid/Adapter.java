package io.github.huyz0.lucid;

import java.util.Map;

/** Connects generated tests to the code under test. */
public interface Adapter {
  /** Puts the code in the test's initial state ({@code init.state()}). */
  void reset(Step init);

  /** Makes the code take a step. Throw if the code refuses it. */
  void run(Step step) throws Exception;

  /** The variables the code can report, by model name. Variables left out are not compared. */
  Map<String, Object> observe();
}
