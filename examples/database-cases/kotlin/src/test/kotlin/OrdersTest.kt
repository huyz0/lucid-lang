import io.zonky.test.db.postgres.embedded.EmbeddedPostgres
import java.sql.Connection
import org.junit.jupiter.api.AfterEach
import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Test

private const val ADD = "INSERT INTO orders (thing) VALUES ('robot')"

class OrdersTest {
    class Printer(val connection: Connection) {
        val printed = mutableListOf<Long>()

        /** Prints all orders that have no mark yet. */
        fun print(): List<Long> {
            val sql = "SELECT id FROM orders WHERE printed_at IS NULL ORDER BY id"
            val rows = connection.createStatement().executeQuery(sql)
            val paper = buildList { while (rows.next()) add(rows.getLong("id")) }
            printed += paper
            return paper
        }

        /** Marks the orders that are on the paper. */
        fun mark(paper: List<Long>) {
            val sql = "UPDATE orders SET printed_at = now() WHERE id = ANY (?)"
            val update = connection.prepareStatement(sql)
            update.setArray(1, connection.createArrayOf("bigint", paper.toTypedArray()))
            update.executeUpdate()
        }
    }

    // Each test has a database of its own, and each person has a connection.
    private val database = EmbeddedPostgres.start()
    private val zoe = database.postgresDatabase.connection
    private val tim = database.postgresDatabase.connection
    private val printer = Printer(database.postgresDatabase.connection)

    init {
        zoe.run("CREATE TABLE orders (id bigserial PRIMARY KEY, thing text, printed_at timestamptz)")
    }

    @AfterEach
    fun stopDatabase() = database.close()

    private fun Connection.run(sql: String) {
        createStatement().use { it.execute(sql) }
    }

    @Test
    fun showsUpLate() {
        zoe.run("BEGIN")
        zoe.run(ADD) // Order 1. Nobody else can see it yet.
        tim.run(ADD) // Order 2.
        val paper = printer.print()
        zoe.run("COMMIT")
        printer.mark(paper)
        printer.mark(printer.print())
        assertEquals(listOf(2L, 1L), printer.printed, "printed")
    }

    @Test
    fun inTheMiddle() {
        zoe.run(ADD) // Order 1.
        val paper = printer.print()
        tim.run(ADD) // Order 2, before the marks.
        printer.mark(paper)
        printer.mark(printer.print())
        assertEquals(listOf(1L, 2L), printer.printed, "printed")
    }
}
