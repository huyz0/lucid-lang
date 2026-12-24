import io.github.huyz0.qedo.QedoTests;
import io.github.huyz0.qedo.TestFile;
import java.nio.file.Path;
import java.util.stream.Stream;
import org.junit.jupiter.api.DynamicTest;
import org.junit.jupiter.api.TestFactory;

class JarTest {
  @TestFactory
  Stream<DynamicTest> theJarFollowsTheModel() throws Exception {
    var file = TestFile.load(Path.of("src/test/resources/tests.json"));
    return QedoTests.dynamicTests(file, () -> new JavaJarBinding(new Jar()));
  }
}
