package io.github.huyz0.lucid;

import java.util.function.Supplier;
import java.util.stream.Stream;
import org.junit.jupiter.api.DynamicTest;

/**
 * JUnit 5 support: one dynamic test per generated test.
 *
 * <pre>{@code
 * @TestFactory
 * Stream<DynamicTest> model() throws IOException {
 *   return LucidTests.dynamicTests(TestFile.load(Path.of("tests.json")), MyAdapter::new);
 * }
 * }</pre>
 */
public final class LucidTests {
  private LucidTests() {}

  public static Stream<DynamicTest> dynamicTests(TestFile file, Supplier<? extends Adapter> newAdapter) {
    return file.tests().stream()
        .map(t -> DynamicTest.dynamicTest(t.name(), () -> {
          String failure = Runner.runTest(file, t, newAdapter.get(), null);
          if (failure != null) {
            throw new AssertionError(failure);
          }
        }));
  }
}
