package bank

import io.github.huyz0.lucid.Adapter
import io.github.huyz0.lucid.LucidTests
import io.github.huyz0.lucid.Runner
import io.github.huyz0.lucid.Sinks
import io.github.huyz0.lucid.Step
import io.github.huyz0.lucid.TestFile
import io.github.huyz0.lucid.Tracer
import java.nio.file.Files
import java.util.concurrent.CountDownLatch
import kotlin.concurrent.thread
import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Assertions.assertTrue
import org.junit.jupiter.api.Assumptions.assumeTrue
import org.junit.jupiter.api.DynamicTest
import org.junit.jupiter.api.Test
import org.junit.jupiter.api.TestFactory

/** The model, and the `lucid` command named by LUCID (CI builds it first). */
private const val MODEL = "../../../../examples/bank.lucid"

private fun lucid(): String = System.getenv("LUCID").orEmpty().also { assumeTrue(it.isNotEmpty(), "set LUCID to run") }

/** Runs `lucid` and returns its exit code and output. */
private fun run(vararg args: String): Pair<Int, String> {
    val p = ProcessBuilder(lucid(), *args).redirectError(ProcessBuilder.Redirect.DISCARD).start()
    val out = p.inputStream.bufferedReader().readText()
    return p.waitFor() to out
}

private fun quiet() = Tracer { }

class BankAdapter(private val bank: Bank) : Adapter {
    override fun reset(init: Step) =
        bank.set((init.state()["alice"] as Number).toInt(), (init.state()["bob"] as Number).toInt())

    override fun run(step: Step) {
        if (!bank.transfer(step.intId())) throw IllegalStateException("transfer refused")
    }

    override fun observe(): Map<String, Any> = bank.balances().let { (a, b) -> mapOf("alice" to a, "bob" to b) }
}

class BankTest {
    private fun tests() = TestFile.parse(run("tests", MODEL).second)

    @TestFactory
    fun generatedTestsPassTheLockedBank(): List<DynamicTest> =
        LucidTests.dynamicTests(tests()) { BankAdapter(LockedBank(quiet())) }.toList()

    @Test
    fun generatedTestsFindTheStrictBank() {
        val r = Runner.run(tests()) { BankAdapter(StrictBank(quiet())) }
        assertTrue("✗ test 1: step 3 (Teller[1] transfer): the code refused it: transfer refused" in r.summary(), r.summary())
    }

    /** Two tellers at once until Alice is empty, then `lucid verify` on the log. */
    private fun concurrentRun(make: (Tracer) -> Bank): Pair<Int, String> {
        lucid()
        val log = Sinks.memory()
        val bank = make(Tracer(log))
        val start = CountDownLatch(1)
        val tellers = (1..2).map { t -> thread { start.await(); while (bank.transfer(t)) Unit } }
        start.countDown()
        tellers.forEach { it.join() }
        val file = Files.createTempFile("bank", ".log")
        Files.writeString(file, log.lines())
        return run("verify", MODEL, file.toString())
    }

    @Test
    fun traceCheckingPassesTheLockedBank() {
        val (code, out) = concurrentRun { LockedBank(it) }
        assertEquals(0, code, out)
        assertTrue("✓ the run conforms (3 events)" in out, out)
    }

    @Test
    fun traceCheckingFindsTheLostUpdate() {
        val (code, out) = concurrentRun { RacyBank(it) }
        assertEquals(1, code, out)
        assertTrue("the model has alice = 10, the log has 20" in out, out)
    }
}
