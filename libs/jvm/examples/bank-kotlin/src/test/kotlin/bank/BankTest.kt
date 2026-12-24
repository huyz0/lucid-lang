package bank

import io.github.huyz0.qedo.Explore
import io.github.huyz0.qedo.QedoTests
import io.github.huyz0.qedo.Runner
import io.github.huyz0.qedo.Schedule
import io.github.huyz0.qedo.TestFile
import io.github.huyz0.qedo.Tracer
import java.nio.file.Files
import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Assertions.assertThrows
import org.junit.jupiter.api.Assertions.assertTrue
import org.junit.jupiter.api.Assumptions.assumeTrue
import org.junit.jupiter.api.DynamicTest
import org.junit.jupiter.api.Test
import org.junit.jupiter.api.TestFactory

/** The model, and the `qedo` command named by QEDO (CI builds it first). */
private const val MODEL = "src/main/kotlin/bank/Bank.kt"

private fun qedo(): String = System.getenv("QEDO").orEmpty().also { assumeTrue(it.isNotEmpty(), "set QEDO to run") }

/** Runs `qedo` and returns its exit code and output. */
private fun run(vararg args: String): Pair<Int, String> {
    val p = ProcessBuilder(qedo(), *args).redirectError(ProcessBuilder.Redirect.DISCARD).start()
    val out = p.inputStream.bufferedReader().readText()
    return p.waitFor() to out
}

private fun quiet() = Tracer { }

class BankTest {
    @Test fun accountLifecycle() {
        val bank = LockedBank(quiet())
        assertTrue(!bank.closeAccount(2) && !bank.openAccount(-1))
        assertTrue(bank.openAccount(17) && bank.openAccount(42) && !bank.openAccount(17))
        assertTrue(bank.transfer(2))
        assertTrue(bank.closeAccount(17) && !bank.closeAccount(17) && bank.openAccount(17))
        assertTrue(bank.closeAccount(42) && bank.transfer(1))
        assertEquals(10 to 20, bank.balances())

        val book = Book()
        assertTrue(book.openAccount(17))
        val old = book.accounts.getValue(17)
        old.balance = 5
        assertTrue(!book.closeAccount(17) && !book.openAccount(17))
        assertTrue(book.accounts[17] === old)
        old.balance = 0
        assertTrue(book.closeAccount(17) && !book.accounts.containsKey(17))
        assertTrue(book.openAccount(17))
        old.balance = 99
        assertEquals(0, book.accounts.getValue(17).balance)
    }

    private fun tests() = TestFile.parse(run("tests", "--negative", MODEL).second)

    @TestFactory
    fun generatedTestsPassTheLockedBank(): List<DynamicTest> =
        QedoTests.dynamicTests(tests()) { KotlinBankBinding(LockedBank(quiet())) }.toList()

    @Test
    fun generatedTestsFindTheStrictBank() {
        val r = Runner.run(tests()) { KotlinBankBinding(StrictBank(quiet())) }
        assertTrue("✗ test 1: step 3 (Teller[1] transfer): the code refused it: refused enabled action" in r.summary(), r.summary())
    }

    @Test
    fun disabledActionMustBeRefused() {
        val r = Runner.run(tests()) {
            KotlinBankBinding(object : LockedBank(quiet()) {
                override fun transfer(teller: Int): Boolean {
                    super.transfer(teller)
                    return true
                }
            })
        }
        assertTrue("accepted disabled action" in r.summary(), r.summary())
    }

    private fun replay(plan: String, buggy: Boolean) = Schedule.replay(plan) { tracer ->
        val bank: Bank = if (buggy) RacyBank(tracer) else LockedBank(tracer)
        java.util.function.IntPredicate(bank::transfer)
    }

    private fun tellers(newBank: (Tracer) -> Bank) = { tracer: Tracer ->
        val bank = newBank(tracer)
        Explore.Calls { bank.balances().let { mapOf("alice" to it.first, "bob" to it.second) } }
            .call("Teller 1") { bank.transfer(1) }
            .call("Teller 2") { bank.transfer(2) }
    }

    @Test
    fun noOrderLosesATransfer() {
        qedo()
        assertEquals("orders of 2 calls that follow the model: 6", Explore.explore(MODEL, tellers(::LockedBank)))
    }

    @Test
    fun exploreFindsTheLostUpdate() {
        qedo()
        val why = assertThrows(AssertionError::class.java) { Explore.explore(MODEL, tellers(::RacyBank)) }.message!!
        for (part in listOf("4 of 6 orders fail", "In the order 1,2,2,1", "  1 is Teller 1\n", "the log has 20")) {
            assertTrue(part in why, why)
        }
    }

    @Test
    fun exploreAndReplay(@org.junit.jupiter.api.io.TempDir dir: java.nio.file.Path) {
        val (status, text) = run("schedules", MODEL, "--action", "Teller.transfer")
        assertEquals(0, status)
        val plans = text.trim().lines()
        assertEquals(6, plans.size)
        val failures = mutableMapOf<String, String>()
        for (plan in plans) for (buggy in listOf(false, true)) {
            val log = replay(plan, buggy)
            val file = Files.writeString(dir.resolve("bank.log"), log)
            val (code, out) = run("verify", MODEL, file.toString())
            if (code == 0) {
                assertTrue("conforms (2 events)" in out, out)
            } else {
                assertEquals(1, code, out)
                assertTrue(buggy && "the model has alice = 10, the log has 20" in out, out)
                failures[plan] = log
            }
        }
        assertEquals(4, failures.size)
        val (plan, log) = failures.entries.first()
        assertEquals(log, replay(plan, true))
        System.getenv("QEDO_REPLAY_DIR")?.let {
            Files.writeString(java.nio.file.Path.of(it, "kt.log"), log, java.nio.file.StandardOpenOption.CREATE_NEW)
        }
    }

    @Test fun dynamicTransfers() {
        val b = LockedBank(quiet())
        assertTrue(b.openAccount(17) && b.openAccount(42))
        assertTrue(b.transferBetween(1, 1, 17, 20) && b.transferBetween(2, 17, 42, 7))
        assertTrue(!b.transferBetween(1, 17, 17, 1) && !b.transferBetween(1, 17, 42, 14))
        assertTrue(!b.transferBetween(1, 17, 42, -1) && !b.transferBetween(1, 17, 99, 1))
        assertTrue(!b.closeAccount(17) && b.balanceOf(17) == 13 && b.balanceOf(42) == 7)
        assertTrue(b.transferBetween(1, 17, 42, 13) && b.closeAccount(17) && b.balanceOf(17) == null)
    }

    @Test fun mutateMapDuringTransfer() {
        for (change in listOf("replace", "remove", "insert", "other", "spend")) {
            Schedule.replay(if (change == "spend") "1,2,1,2" else "1,2,1") { tracer ->
                val b = LockedBank(tracer)
                if (change != "insert") b.openAccount(42)
                java.util.function.IntPredicate { id ->
                    if (id == 2) when (change) {
                        "replace" -> b.closeAccount(42) && b.openAccount(42)
                        "remove" -> b.closeAccount(42)
                        "insert" -> b.openAccount(42)
                        "other" -> b.openAccount(99)
                        else -> !b.transferBetween(2, 1, 42, 20) && b.balanceOf(1) == 10 && b.balanceOf(42) == 20
                    } else {
                        val ok = change == "other" || change == "spend"
                        b.transferBetween(1, 1, 42, 20) == ok &&
                            b.balanceOf(1) == (if (ok) 10 else 30) &&
                            b.balanceOf(42) == (if (change == "remove") null else if (ok) 20 else 0)
                    }
                }
            }
        }
    }
}
