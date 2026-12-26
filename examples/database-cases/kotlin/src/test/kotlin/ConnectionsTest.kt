import com.zaxxer.hikari.HikariConfig
import com.zaxxer.hikari.HikariDataSource
import io.zonky.test.db.postgres.embedded.EmbeddedPostgres
import java.sql.Connection
import javax.sql.DataSource
import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Test

class ConnectionsTest {
    class Shop(val pool: DataSource) {
        /** Reads an order, and writes a line into the history. */
        fun show(order: Long): String = pool.connection.use { connection ->
            val query = connection.prepareStatement("SELECT thing FROM orders WHERE id = ?")
            query.setLong(1, order)
            val found = query.executeQuery()
            found.next()
            remember(connection, "Somebody looked at order $order")
            found.getString("thing")
        }

        private fun remember(connection: Connection, line: String) {
            val insert = connection.prepareStatement("INSERT INTO history (line) VALUES (?)")
            insert.setString(1, line)
            insert.executeUpdate()
        }
    }

    @Test
    fun oneConnection() {
        EmbeddedPostgres.start().use { database ->
            val config = HikariConfig()
            config.dataSource = database.postgresDatabase
            config.maximumPoolSize = 1
            config.connectionTimeout = 2000 // Whoever waits 2 seconds gets an error.
            HikariDataSource(config).use { pool ->
                pool.connection.use {
                    val statement = it.createStatement()
                    statement.execute("CREATE TABLE orders (id bigint PRIMARY KEY, thing text)")
                    statement.execute("CREATE TABLE history (line text)")
                    statement.execute("INSERT INTO orders VALUES (1, 'robot')")
                }

                assertEquals("robot", Shop(pool).show(1))
                pool.connection.use {
                    val lines = it.createStatement().executeQuery("SELECT count(*) FROM history")
                    lines.next()
                    assertEquals(1, lines.getInt(1), "lines in the history")
                }
            }
        }
    }
}
