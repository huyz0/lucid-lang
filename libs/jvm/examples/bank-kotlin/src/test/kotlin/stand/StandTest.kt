package stand

import io.github.huyz0.qedo.QedoTests
import io.github.huyz0.qedo.Runner
import io.github.huyz0.qedo.TestFile
import org.junit.jupiter.api.Assertions.assertTrue
import org.junit.jupiter.api.Assumptions.assumeTrue
import org.junit.jupiter.api.DynamicTest
import org.junit.jupiter.api.Test
import org.junit.jupiter.api.TestFactory

class StandTest {
    /** Tests from the `qedo` command that QEDO names (CI builds it first). */
    private fun tests(): TestFile {
        val qedo = System.getenv("QEDO").orEmpty()
        assumeTrue(qedo.isNotEmpty(), "set QEDO to run")
        val p = ProcessBuilder(qedo, "tests", "--negative", "../../../../examples/stand.qed")
            .redirectError(ProcessBuilder.Redirect.DISCARD).start()
        return TestFile.parse(p.inputStream.bufferedReader().readText())
    }

    @TestFactory
    fun generatedTestsPassTheStand(): List<DynamicTest> =
        QedoTests.dynamicTests(tests()) { KotlinStandBinding(Stand()) }.toList()

    @TestFactory
    fun generatedTestsPassTheJavaBooth(): List<DynamicTest> =
        QedoTests.dynamicTests(tests()) { JavaBoothBinding(Booth()) }.toList()

    @Test
    fun generatedTestsFindTheStandsWithMistakes() {
        val hasty = Runner.run(tests()) { KotlinStandBinding(Hasty()) }.summary()
        assertTrue("(pour(n: 2)): expected cups = 2, the code has 3" in hasty, hasty)
        val broken = Runner.run(tests()) { KotlinStandBinding(Broken()) }.summary()
        assertTrue("(sell): refusal check failed" in broken, broken)
        val booth = Runner.run(tests()) { JavaBoothBinding(Booth.Broken()) }.summary()
        assertTrue("(sell): refusal check failed" in booth, booth)
        val mute = Runner.run(tests()) { JavaBoothBinding(Booth.Mute()) }.summary()
        assertTrue("sell returned null, which does not say" in mute, mute)
    }
}
