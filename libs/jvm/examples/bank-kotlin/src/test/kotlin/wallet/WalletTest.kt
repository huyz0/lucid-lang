package wallet

import io.github.huyz0.qedo.QedoTests
import io.github.huyz0.qedo.Runner
import io.github.huyz0.qedo.TestFile
import org.junit.jupiter.api.Assertions.assertTrue
import org.junit.jupiter.api.Assumptions.assumeTrue
import org.junit.jupiter.api.DynamicTest
import org.junit.jupiter.api.Test
import org.junit.jupiter.api.TestFactory

class WalletTest {
    /** Tests from the `qedo` command that QEDO names (CI builds it first). */
    private fun tests(): TestFile {
        val qedo = System.getenv("QEDO").orEmpty()
        assumeTrue(qedo.isNotEmpty(), "set QEDO to run")
        val p = ProcessBuilder(qedo, "tests", "--negative", "../../../../examples/wallet.qed")
            .redirectError(ProcessBuilder.Redirect.DISCARD).start()
        return TestFile.parse(p.inputStream.bufferedReader().readText())
    }

    @TestFactory
    fun generatedTestsPassThePurse(): List<DynamicTest> =
        QedoTests.dynamicTests(tests()) { KotlinWalletBinding(Purse()) }.toList()

    @TestFactory
    fun generatedTestsPassTheJavaPurse(): List<DynamicTest> =
        QedoTests.dynamicTests(tests()) { JavaPocketBinding(JavaPurse()) }.toList()

    @Test
    fun generatedTestsFindTheCarelessPurse() {
        val r = Runner.run(tests()) { KotlinWalletBinding(Careless()) }
        assertTrue("(spend(n: 3)): refusal check failed: accepted disabled action" in r.summary(), r.summary())
    }
}
