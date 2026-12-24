package desk

import io.github.huyz0.qedo.QedoTests
import io.github.huyz0.qedo.Runner
import io.github.huyz0.qedo.TestFile
import org.junit.jupiter.api.Assertions.assertTrue
import org.junit.jupiter.api.Assumptions.assumeTrue
import org.junit.jupiter.api.DynamicTest
import org.junit.jupiter.api.Test
import org.junit.jupiter.api.TestFactory

class DeskTest {
    /** Tests from the `qedo` command that QEDO names (CI builds it first). */
    private fun tests(): TestFile {
        val qedo = System.getenv("QEDO").orEmpty()
        assumeTrue(qedo.isNotEmpty(), "set QEDO to run")
        val p = ProcessBuilder(qedo, "tests", "--negative", "../../../../examples/desk.qed")
            .redirectError(ProcessBuilder.Redirect.DISCARD).start()
        return TestFile.parse(p.inputStream.bufferedReader().readText())
    }

    @TestFactory
    fun generatedTestsPassTheDesk(): List<DynamicTest> =
        QedoTests.dynamicTests(tests()) { KotlinDeskBinding(Desk()) }.toList()

    @TestFactory
    fun generatedTestsPassTheJavaCounter(): List<DynamicTest> =
        QedoTests.dynamicTests(tests()) { JavaCounterBinding(Counter()) }.toList()

    @Test
    fun generatedTestsFindTheDesksWithMistakes() {
        val forgetful = Runner.run(tests()) { KotlinDeskBinding(Forgetful()) }.summary()
        assertTrue("(finish): expected helped = [\"ana\"], the code has []" in forgetful, forgetful)
        // Without `reset`, a wrong start must fail.
        val shut = Runner.run(tests()) { JavaCounterBinding(Counter.Shut()) }.summary()
        assertTrue("initial state: expected open = true, the code has false" in shut, shut)
    }
}
