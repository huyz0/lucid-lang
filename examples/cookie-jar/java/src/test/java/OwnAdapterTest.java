import io.github.huyz0.qedo.Adapter;
import io.github.huyz0.qedo.QedoTests;
import io.github.huyz0.qedo.Step;
import io.github.huyz0.qedo.TestFile;
import java.nio.file.Path;
import java.util.Map;
import java.util.stream.Stream;
import org.junit.jupiter.api.DynamicTest;
import org.junit.jupiter.api.TestFactory;

class OwnAdapterTest {
  static class OwnAdapter implements Adapter {
    private final Jar jar = new Jar();

    /** Nothing to do: a new jar is always full, as in the model. */
    @Override
    public void reset(Step first) {}

    /** Lets a kid take a cookie, and compares the answer with the one that the test wants. */
    @Override
    public void run(Step step) {
      if (!step.step().equals("take")) throw new IllegalStateException("the jar has no " + step.step());
      boolean got = jar.take(step.intId());
      boolean want = !step.refuse();
      if (got != want) throw new IllegalStateException("the jar said " + got + ", the model says " + want);
    }

    /** Looks into the jar. */
    @Override
    public Map<String, Object> observe() {
      return Map.of("cookies", jar.getCookies(), "eaten", jar.getEaten());
    }
  }

  @TestFactory
  Stream<DynamicTest> ownAdapter() throws Exception {
    var file = TestFile.load(Path.of("src/test/resources/tests.json"));
    return QedoTests.dynamicTests(file, OwnAdapter::new);
  }
}
