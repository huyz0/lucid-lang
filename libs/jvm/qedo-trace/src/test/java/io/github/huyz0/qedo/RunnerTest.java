package io.github.huyz0.qedo;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.TreeSet;
import java.util.stream.Collectors;
import org.junit.jupiter.api.DynamicTest;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.TestFactory;
import org.junit.jupiter.api.io.TempDir;

class RunnerTest {
  @Test
  void arguments() {
    List<Step> steps = TestFile.parse("""
        {"qedo_tests":1,"tests":[{"steps":[{"init":true},
         {"step":"take","actor":"C","id":1,"args":{"n":2,"who":"ana"}},{"step":"put"}]}]}""").tests().get(0).steps();
    Step take = steps.get(1);
    assertEquals(2L, take.arg("n"));
    assertEquals("ana", take.arg("who"));
    assertEquals("C[1] take(n: 2, who: ana)", take.describe());
    Step put = steps.get(2);
    assertEquals(Map.of(), put.args());
    assertEquals("put", put.describe());
    assertEquals("the test has no argument `n`; write the tests again with `qedo tests`",
        assertThrows(IllegalStateException.class, () -> put.arg("n")).getMessage());
  }

  static final String COUNTER = """
      {"qedo_tests":1,"model":"Counter","types":{"n":"int","s":{"set":"int"}},"tests":[
       {"name":"up","steps":[{"init":true,"state":{"n":0,"s":[]}},{"step":"Up","state":{"n":1,"s":[1]}}]},
       {"name":"twice","steps":[{"init":true,"state":{"n":0,"s":[]}},{"step":"Up","actor":"C","id":1,"state":{"n":1,"s":[1]}},{"step":"Up","actor":"C","id":2,"state":{"n":2,"s":[2,1]}}]}]}""";

  static final class Counter implements Adapter {
    final int by;
    // Not the initial state, so a test fails unless reset is called.
    long n = -1;
    final Set<Long> s = new TreeSet<>();

    Counter(int by) {
      this.by = by;
    }

    @Override
    public void reset(Step init) {
      n = ((Number) init.state().get("n")).longValue();
    }

    @Override
    public void run(Step step) throws Exception {
      if (!"Up".equals(step.step())) {
        throw new Exception("unknown step");
      }
      n += by;
      s.add(n);
    }

    @Override
    public Map<String, Object> observe() {
      return Map.of("n", n, "s", s);
    }
  }

  record Fake(Exception err, Map<String, Object> seen) implements Adapter {
    @Override
    public void reset(Step init) {}

    @Override
    public void run(Step step) throws Exception {
      if (err != null) {
        throw err;
      }
    }

    @Override
    public Map<String, Object> observe() {
      return seen;
    }
  }

  @Test
  void parsesFiles() {
    TestFile f = TestFile.parse(COUNTER);
    assertEquals("Counter", f.model());
    Step s = f.tests().get(1).steps().get(1);
    assertEquals(new Step(false, "Up", "C", 1L, Map.of("n", 1L, "s", List.of(1L)), false), s);
    assertEquals("C[1]", s.who());
    assertEquals(1, s.intId());
    TestFile bare = TestFile.parse("{\"qedo_tests\":1,\"tests\":[{\"steps\":[{\"init\":true,\"open\":true,\"state\":3}]}]}");
    assertEquals("", bare.model());
    assertEquals(Map.of(), bare.types());
    assertEquals("test", bare.tests().get(0).name());
    assertEquals(new Step(true, null, null, null, Map.of(), true), bare.tests().get(0).steps().get(0));
  }

  @Test
  void rejectsOtherFiles() {
    Map<String, String> cases = Map.of(
        "x", "not a test file: ",
        "[]", "`qedo_tests` must be 1",
        "{\"qedo_tests\":2}", "`qedo_tests` must be 1",
        "{\"qedo_tests\":1}", "no `tests`",
        "{\"qedo_tests\":1,\"tests\":[1]}", "a test needs `steps`",
        "{\"qedo_tests\":1,\"tests\":[{}]}", "a test needs `steps`",
        "{\"qedo_tests\":1,\"tests\":[{\"steps\":[1]}]}", "a step must be an object",
        "{\"qedo_tests\":1,\"tests\":[{\"steps\":[]}]}", "must start with its initial state",
        "{\"qedo_tests\":1,\"tests\":[{\"steps\":[{\"step\":\"a\"}]}]}", "must start with its initial state");
    cases.forEach((text, msg) -> {
      IllegalArgumentException e = assertThrows(IllegalArgumentException.class, () -> TestFile.parse(text), text);
      assertTrue(e.getMessage().contains(msg), text + ": " + e.getMessage());
    });
  }

  @Test
  void loadsFiles(@TempDir Path dir) throws Exception {
    Path p = dir.resolve("t.json");
    Files.writeString(p, COUNTER);
    assertEquals(2, TestFile.load(p).tests().size());
  }

  @Test
  void runsTests() {
    TestFile f = TestFile.parse(COUNTER);
    Report r = Runner.run(f, () -> new Counter(1));
    assertTrue(r.passed());
    assertEquals("2 of 2 tests passed\n", r.summary());
    r.assertPassed();
    Report bad = Runner.run(f, () -> new Counter(2));
    assertFalse(bad.passed());
    assertEquals("0 of 2 tests passed\n  ✗ up: step 1 (Up): expected n = 1, the code has 2\n  ✗ twice: step 1 (C[1] Up): expected n = 1, the code has 2\n", bad.summary());
    AssertionError e = assertThrows(AssertionError.class, bad::assertPassed);
    assertEquals(bad.summary(), e.getMessage());
  }

  @Test
  void reportsFailures() {
    TestFile f = TestFile.parse(COUNTER);
    assertEquals("step 1 (Up): the code refused it: no",
        Runner.run(f, () -> new Fake(new Exception("no"), Map.of())).results().get(0).failure());
    assertEquals("initial state: the code reports `m`, which the model does not have",
        Runner.run(f, () -> new Fake(null, Map.of("m", 1))).results().get(0).failure());
    TestFile open = TestFile.parse("{\"qedo_tests\":1,\"tests\":[{\"name\":\"t\",\"steps\":[{\"init\":true,\"state\":{\"b\":false}},{\"step\":\"Pick\",\"open\":true,\"state\":{\"b\":true}}]}]}");
    assertEquals("step 1 (Pick): expected b = true, the code has false (the model allows other outcomes here; make the code take this one)",
        Runner.run(open, () -> new Fake(null, Map.of("b", false))).results().get(0).failure());
    TestFile shut = TestFile.parse("{\"qedo_tests\":1,\"tests\":[{\"name\":\"t\",\"steps\":[{\"init\":true,\"state\":{\"b\":false}},{\"state\":{\"b\":true}}]}]}");
    assertEquals("step 1 (): expected b = true, the code has false",
        Runner.run(shut, () -> new Fake(null, Map.of("b", false))).results().get(0).failure());
    assertNull(Runner.run(f, () -> new Counter(1)).results().get(0).failure());
  }

  @Test
  void recordsObservedStates() {
    TestFile f = TestFile.parse(COUNTER);
    Sinks.Memory log = Sinks.memory();
    Runner.run(f, () -> new Counter(1), name -> new Tracer(log).withRun(name));
    assertEquals(List.of(
        "{\"init\":true,\"state\":{\"n\":0,\"s\":[]},\"run\":\"up\",\"seq\":0}",
        "{\"step\":\"Up\",\"state\":{\"n\":1,\"s\":[1]},\"run\":\"up\",\"seq\":1}",
        "{\"init\":true,\"state\":{\"n\":0,\"s\":[]},\"run\":\"twice\",\"seq\":0}",
        "{\"step\":\"Up\",\"actor\":\"C\",\"id\":1,\"state\":{\"n\":1,\"s\":[1]},\"run\":\"twice\",\"seq\":1}",
        "{\"step\":\"Up\",\"actor\":\"C\",\"id\":2,\"state\":{\"n\":2,\"s\":[1,2]},\"run\":\"twice\",\"seq\":2}"),
        log.events());
    TestFile single = TestFile.parse("{\"qedo_tests\":1,\"tests\":[{\"name\":\"t\",\"steps\":[{\"init\":true,\"state\":{}},{\"step\":\"go\",\"actor\":\"Server\",\"state\":{}}]}]}");
    Sinks.Memory log2 = Sinks.memory();
    Runner.run(single, () -> new Fake(null, Map.of()), name -> new Tracer(log2));
    assertEquals("{\"step\":\"go\",\"actor\":\"Server\",\"seq\":1}", log2.events().get(1));
  }

  @TestFactory
  java.util.stream.Stream<DynamicTest> dynamicTestsPass() {
    return QedoTests.dynamicTests(TestFile.parse(COUNTER), () -> new Counter(1));
  }

  @Test
  void dynamicTestsFail() throws Throwable {
    List<DynamicTest> tests = QedoTests.dynamicTests(TestFile.parse(COUNTER), () -> new Counter(3)).collect(Collectors.toList());
    assertEquals(List.of("up", "twice"), tests.stream().map(DynamicTest::getDisplayName).toList());
    AssertionError e = assertThrows(AssertionError.class, () -> tests.get(0).getExecutable().execute());
    assertEquals("step 1 (Up): expected n = 1, the code has 3", e.getMessage());
  }

  @Test
  void whoNamesTheCopy() {
    assertNull(new Step(false, "go", null, null, Map.of(), false).who());
    assertEquals("A", new Step(false, "go", "A", null, Map.of(), false).who());
    assertEquals("A[2]", new Step(false, "go", "A", 2L, Map.of(), false).who());
    assertEquals("A[x]", new Step(false, "go", "A", "x", Map.of(), false).who());
    assertEquals(0, new Step(false, "go", "A", "x", Map.of(), false).intId());
    assertEquals("A[2] go", new Step(false, "go", "A", 2L, Map.of(), false).describe());
  }

  private static Object j(String s) {
    return Json.parse(s);
  }

  @Test
  void comparesValuesOfTypes() {
    String[][] cases = {
        {"{\"set\":\"int\"}", "[1,2]", "[2,1]", "true"},
        {"{\"set\":\"int\"}", "[1,2]", "[2,3]", "false"},
        {"{\"set\":\"int\"}", "[1,2]", "[1]", "false"},
        {"{\"set\":\"int\"}", "[1]", "[1,2]", "false"},
        {"{\"set\":\"int\"}", "[1]", "[1,1]", "false"},
        {"{\"set\":\"int\"}", "[1,2]", "[1,1]", "false"},
        {"{\"set\":\"int\"}", "[1,1]", "[1,2]", "false"},
        {"{\"set\":\"int\"}", "[1]", "{\"a\":1}", "false"},
        {"{\"set\":\"int\"}", "{\"a\":1}", "[1]", "false"},
        {"{\"set\":{\"set\":\"int\"}}", "[[1,2],[3]]", "[[3],[2,1]]", "true"},
        {"null", "1", "1.0", "true"},
        {"null", "1", "2", "false"},
        {"null", "1.5", "1.5", "true"},
        {"null", "10", "9.999999999999999999999999999999999", "false"},
        {"null", "9007199254740992", "9007199254740992.5", "false"},
        {"null", "10", "10.0", "true"},
        {"null", "9007199254740992", "9007199254740993", "false"},
        {"null", "9223372036854775807", "9223372036854775807", "true"},
        {"null", "9223372036854775807", "9223372036854775808", "false"},
        {"null", "1000000000000000", "1E15", "true"},
        {"null", "1152921504606846976", "1.15292150460684698E18", "true"},
        {"null", "1E999", "1E999", "true"},
        {"null", "1E999", "9223372036854775807", "false"},
        {"null", "[1,2]", "[2,1]", "false"},
        {"null", "[1]", "[1,2]", "false"},
        {"null", "[1]", "{\"a\":1}", "false"},
        {"null", "\"a\"", "\"a\"", "true"},
        {"{\"list\":{\"set\":\"int\"}}", "[[1,2]]", "[[2,1]]", "true"},
        {"{\"tuple\":[\"int\",{\"set\":\"int\"}]}", "[1,[1,2]]", "[1,[2,1]]", "true"},
        {"{\"tuple\":[\"int\",{\"set\":\"int\"}]}", "[1,[1,2]]", "[2,[2,1]]", "false"},
        {"{\"map\":[\"int\",{\"set\":\"int\"}]}", "{\"1\":[1,2]}", "{\"1\":[2,1]}", "true"},
        {"{\"map\":[\"int\",{\"set\":\"int\"}]}", "{\"1\":[1,2]}", "{\"2\":[2,1]}", "false"},
        {"{\"map\":[\"int\",{\"set\":\"int\"}]}", "{\"1\":[1]}", "{\"1\":[1],\"2\":[]}", "false"},
        {"{\"map\":[\"int\",{\"set\":\"int\"}]}", "{\"1\":[1]}", "[[1,[1]]]", "false"},
        {"{\"optional\":{\"set\":\"int\"}}", "null", "null", "true"},
        {"{\"optional\":{\"set\":\"int\"}}", "[1,2]", "[2,1]", "true"},
        {"{\"optional\":{\"set\":\"int\"}}", "null", "[]", "false"},
        {"{\"optional\":{\"set\":\"int\"}}", "[]", "null", "false"},
        {"{\"optional\":{\"list\":\"int\"}}", "[1]", "[2]", "false"},
        {"{\"record\":{\"s\":{\"set\":\"int\"},\"n\":\"int\"}}", "{\"s\":[1,2],\"n\":1}", "{\"n\":1,\"s\":[2,1]}", "true"},
        {"{\"record\":{\"s\":{\"set\":\"int\"},\"n\":\"int\"}}", "{\"s\":[1,2],\"n\":1}", "{\"n\":1}", "false"},
        {"{\"record\":{\"s\":{\"set\":\"int\"},\"n\":\"int\"}}", "{\"s\":[1,2],\"n\":1}", "{\"n\":1,\"t\":[1,2]}", "false"},
        {"\"int\"", "{\"a\":1}", "{\"a\":1}", "true"},
        {"{\"variant\":{\"Put\":{\"s\":{\"set\":\"int\"}},\"Empty\":{}}}", "{\"Put\":{\"s\":[1,2]}}", "{\"Put\":{\"s\":[2,1]}}", "true"},
        {"{\"variant\":{\"Put\":{\"s\":{\"set\":\"int\"}},\"Empty\":{}}}", "{\"Put\":{\"s\":[1,2]}}", "{\"Put\":{\"s\":[3]}}", "false"},
        {"{\"variant\":{\"Put\":{\"s\":{\"set\":\"int\"}},\"Empty\":{}}}", "{\"Put\":{\"s\":[]}}", "{\"Get\":{\"s\":[]}}", "false"},
        {"{\"variant\":{\"Put\":{\"s\":{\"set\":\"int\"}},\"Empty\":{}}}", "{\"Put\":{\"s\":[]}}", "{\"Put\":{\"s\":[]},\"Get\":{}}", "false"},
        {"{\"variant\":{\"Put\":{\"s\":{\"set\":\"int\"}},\"Empty\":{}}}", "{\"Put\":{\"s\":[]},\"Get\":{}}", "{\"Put\":{\"s\":[]}}", "false"},
        {"{\"variant\":{\"Put\":{\"s\":{\"set\":\"int\"}},\"Empty\":{}}}", "{\"Put\":{\"s\":[]}}", "\"Empty\"", "false"},
        {"{\"variant\":{\"Put\":{\"s\":{\"set\":\"int\"}},\"Empty\":{}}}", "{\"Odd\":{}}", "{\"Odd\":{}}", "true"},
        {"{\"variant\":{\"Put\":{\"s\":{\"set\":\"int\"}},\"Empty\":{}}}", "\"Empty\"", "\"Empty\"", "true"},
        {"{\"variant\":{\"Put\":{\"s\":{\"set\":\"int\"}},\"Empty\":{}}}", "\"Empty\"", "{\"Put\":{\"s\":[]}}", "false"},
    };
    List<String> wrong = new ArrayList<>();
    for (String[] c : cases) {
      if (Runner.same(j(c[0]), j(c[1]), j(c[2])) != Boolean.parseBoolean(c[3])) {
        wrong.add(String.join(" ", c));
      }
    }
    assertEquals(List.of(), wrong);
    Map<String, Object> m = new HashMap<>();
    m.put("a", null);
    assertTrue(Runner.same(null, m, Map.of("a", 1)) == false);
  }

  @Test
  void passedTestsAreNoted(@TempDir Path dir) throws Exception {
    TestFile file = TestFile.parse("{\"qedo_tests\":1,\"id\":\"ab12\",\"tests\":[]}");
    assertEquals("ab12", file.id());
    assertEquals("", new TestFile("", Map.of(), List.of()).id());
    Path path = dir.resolve("receipt");
    // Qedo makes the file, so nobody else does.
    Receipt.passed(path.toString(), file, "up");
    assertFalse(Files.exists(path));
    Files.createFile(path);
    Receipt.passed(null, file, "up");
    Receipt.passed("", file, "up");
    Receipt.passed(path.toString(), file, "up");
    Receipt.passed(path.toString(), file, "twice");
    assertEquals("ab12\tup\nab12\ttwice\n", Files.readString(path));

    TestFile counter = TestFile.parse(COUNTER);
    TestFile.TestCase up = counter.tests().get(0);
    Files.writeString(path, "");
    assertNull(Runner.runTest(counter, up, new Counter(1), null, path.toString()));
    assertEquals("\tup\n", Files.readString(path));
    assertNotNull(Runner.runTest(counter, up, new Counter(2), null, path.toString()));
    assertEquals("\tup\n", Files.readString(path));
  }
}
