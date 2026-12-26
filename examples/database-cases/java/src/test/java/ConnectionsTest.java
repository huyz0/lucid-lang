import static org.junit.jupiter.api.Assertions.assertEquals;

import com.zaxxer.hikari.HikariConfig;
import com.zaxxer.hikari.HikariDataSource;
import io.zonky.test.db.postgres.embedded.EmbeddedPostgres;
import java.sql.Connection;
import java.sql.SQLException;
import javax.sql.DataSource;
import org.junit.jupiter.api.Test;

class ConnectionsTest {
  record Shop(DataSource pool) {
    /** Reads an order, and writes a line into the history. */
    String show(int order) throws SQLException {
      try (var connection = pool.getConnection();
          var query = connection.prepareStatement("SELECT thing FROM orders WHERE id = ?")) {
        query.setLong(1, order);
        try (var found = query.executeQuery()) {
          found.next();
          remember(connection, "Somebody looked at order " + order);
          return found.getString("thing");
        }
      }
    }

    void remember(Connection connection, String line) throws SQLException {
      try (var insert = connection.prepareStatement("INSERT INTO history (line) VALUES (?)")) {
        insert.setString(1, line);
        insert.executeUpdate();
      }
    }
  }

  @Test
  void oneConnection() throws Exception {
    var config = new HikariConfig();
    config.setMaximumPoolSize(1);
    config.setConnectionTimeout(2000); // Whoever waits 2 seconds gets an error.
    try (var database = EmbeddedPostgres.start()) {
      config.setDataSource(database.getPostgresDatabase());
      try (var pool = new HikariDataSource(config)) {
        try (var connection = pool.getConnection(); var statement = connection.createStatement()) {
          statement.execute("CREATE TABLE orders (id bigint PRIMARY KEY, thing text)");
          statement.execute("CREATE TABLE history (line text)");
          statement.execute("INSERT INTO orders VALUES (1, 'robot')");
        }

        assertEquals("robot", new Shop(pool).show(1));
        try (var connection = pool.getConnection();
            var statement = connection.createStatement();
            var lines = statement.executeQuery("SELECT count(*) FROM history")) {
          lines.next();
          assertEquals(1, lines.getInt(1), "lines in the history");
        }
      }
    }
  }
}
