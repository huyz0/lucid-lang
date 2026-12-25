import io.github.huyz0.qedo.Adapter
import io.github.huyz0.qedo.QedoTests
import io.github.huyz0.qedo.Step
import io.github.huyz0.qedo.TestFile
import org.junit.jupiter.api.TestFactory
import java.nio.file.Path

class OwnAdapterTest {
    class OwnAdapter : Adapter {
        private val jar = Jar()

        /** Nothing to do: a new jar is always full, as in the model. */
        override fun reset(first: Step) {}

        /** Lets a kid take a cookie, and compares the answer with the one that the test wants. */
        override fun run(step: Step) {
            check(step.step() == "take") { "the jar has no ${step.step()}" }
            val got = jar.take(step.intId())
            val want = !step.refuse()
            check(got == want) { "the jar said $got, the model says $want" }
        }

        /** Looks into the jar. */
        override fun observe(): Map<String, Any?> =
            mapOf("cookies" to jar.cookies, "eaten" to jar.eaten)
    }

    @TestFactory
    fun ownAdapter() =
        QedoTests.dynamicTests(TestFile.load(Path.of("src/test/resources/tests.json"))) { OwnAdapter() }
}
