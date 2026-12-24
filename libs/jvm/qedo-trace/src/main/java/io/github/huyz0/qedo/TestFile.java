package io.github.huyz0.qedo;

import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;

/**
 * A file written by {@code qedo tests}.
 *
 * @param model the model's name
 * @param types each variable's type, as {@code qedo tests} describes it
 * @param tests the tests
 * @param id tells the tests of this file from others; empty if the file has none
 */
public record TestFile(
    String model, Map<String, Object> types, List<TestCase> tests, String id) {
  /** Tests that do not come from a file. */
  public TestFile(String model, Map<String, Object> types, List<TestCase> tests) {
    this(model, types, tests, "");
  }

  /**
   * A test: the initial state, then the steps to take.
   *
   * @param name the test's name
   * @param steps the initial state first, then the steps
   */
  public record TestCase(String name, List<Step> steps) {}

  /** Reads a test file from disk. */
  public static TestFile load(Path path) throws IOException {
    return parse(Files.readString(path));
  }

  /** Reads a test file; throws {@link IllegalArgumentException} if it is not one. */
  @SuppressWarnings("unchecked")
  public static TestFile parse(String text) {
    Object doc;
    try {
      doc = Json.parse(text);
    } catch (IllegalArgumentException e) {
      throw new IllegalArgumentException("not a test file: " + e.getMessage(), e);
    }
    if (!(doc instanceof Map<?, ?> m) || !Long.valueOf(1).equals(m.get("qedo_tests"))) {
      throw new IllegalArgumentException("not a test file: `qedo_tests` must be 1");
    }
    if (!(m.get("tests") instanceof List<?> rawTests)) {
      throw new IllegalArgumentException("not a test file: no `tests`");
    }
    List<TestCase> tests = new ArrayList<>();
    for (Object t : rawTests) {
      if (!(t instanceof Map<?, ?> tm) || !(tm.get("steps") instanceof List<?> rawSteps)) {
        throw new IllegalArgumentException("a test needs `steps`");
      }
      List<Step> steps = new ArrayList<>();
      for (Object s : rawSteps) {
        if (!(s instanceof Map<?, ?> sm)) {
          throw new IllegalArgumentException("a step must be an object");
        }
        steps.add(new Step(
            Boolean.TRUE.equals(sm.get("init")),
            sm.get("step") instanceof String x ? x : null,
            sm.get("actor") instanceof String x ? x : null,
            sm.get("id"),
            sm.get("args") instanceof Map<?, ?> args ? (Map<String, Object>) args : Map.of(),
            sm.get("state") instanceof Map<?, ?> st ? (Map<String, Object>) st : new LinkedHashMap<>(),
            Boolean.TRUE.equals(sm.get("open")), Boolean.TRUE.equals(sm.get("refuse"))));
      }
      if (steps.isEmpty() || !steps.get(0).init()) {
        throw new IllegalArgumentException("a test must start with its initial state");
      }
      tests.add(new TestCase(tm.get("name") instanceof String n ? n : "test", steps));
    }
    return new TestFile(
        m.get("model") instanceof String s ? s : "",
        m.get("types") instanceof Map<?, ?> ty ? (Map<String, Object>) ty : new LinkedHashMap<>(),
        tests,
        m.get("id") instanceof String s ? s : "");
  }
}
