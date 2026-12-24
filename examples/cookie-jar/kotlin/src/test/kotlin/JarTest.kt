import io.github.huyz0.qedo.QedoTests
import io.github.huyz0.qedo.TestFile
import org.junit.jupiter.api.TestFactory
import java.nio.file.Path

class JarTest {
    @TestFactory
    fun theJarFollowsTheModel() =
        QedoTests.dynamicTests(TestFile.load(Path.of("src/test/resources/tests.json"))) {
            KotlinJarBinding(Jar())
        }
}
