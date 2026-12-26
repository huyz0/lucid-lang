import static org.junit.jupiter.api.Assertions.assertEquals;

import io.zonky.test.db.postgres.embedded.EmbeddedPostgres;
import java.sql.Connection;
import java.sql.SQLException;
import java.util.ArrayList;
import java.util.List;
import org.junit.jupiter.api.AfterEach;
import org.junit.jupiter.api.BeforeEach;
import org.junit.jupiter.api.Test;

class OrdersTest {
  static class Printer {
    final Connection connection;
    final List<Long> printed = new ArrayList<>();

    Printer(Connection connection) {
      this.connection = connection;
    }

    /** Prints all orders that have no mark yet. */
    List<Long> print() throws SQLException {
      var sql = "SELECT id FROM orders WHERE printed_at IS NULL ORDER BY id";
      var paper = new ArrayList<Long>();
      try (var query = connection.prepareStatement(sql); var rows = query.executeQuery()) {
        while (rows.next()) paper.add(rows.getLong("id"));
      }
      printed.addAll(paper);
      return paper;
    }

    /** Marks the orders that are on the paper. */
    void mark(List<Long> paper) throws SQLException {
      var sql = "UPDATE orders SET printed_at = now() WHERE id = ANY (?)";
      try (var update = connection.prepareStatement(sql)) {
        update.setArray(1, connection.createArrayOf("bigint", paper.toArray()));
        update.executeUpdate();
      }
    }
  }

  static final String ADD = "INSERT INTO orders (thing) VALUES ('robot')";

  // Each test has a database of its own, and each person has a connection.
  EmbeddedPostgres database;
  Connection zoe;
  Connection tim;
  Printer printer;

  @BeforeEach
  void startDatabase() throws Exception {
    database = EmbeddedPostgres.start();
    zoe = database.getPostgresDatabase().getConnection();
    tim = database.getPostgresDatabase().getConnection();
    printer = new Printer(database.getPostgresDatabase().getConnection());
    run(zoe, "CREATE TABLE orders (id bigserial PRIMARY KEY, thing text, printed_at timestamptz)");
  }

  @AfterEach
  void stopDatabase() throws Exception {
    database.close();
  }

  static void run(Connection connection, String sql) throws SQLException {
    try (var statement = connection.createStatement()) {
      statement.execute(sql);
    }
  }

  @Test
  void showsUpLate() throws SQLException {
    run(zoe, "BEGIN");
    run(zoe, ADD); // Order 1. Nobody else can see it yet.
    run(tim, ADD); // Order 2.
    var paper = printer.print();
    run(zoe, "COMMIT");
    printer.mark(paper);
    printer.mark(printer.print());
    assertEquals(List.of(2L, 1L), printer.printed, "printed");
  }

  @Test
  void inTheMiddle() throws SQLException {
    run(zoe, ADD); // Order 1.
    var paper = printer.print();
    run(tim, ADD); // Order 2, before the marks.
    printer.mark(paper);
    printer.mark(printer.print());
    assertEquals(List.of(1L, 2L), printer.printed, "printed");
  }
}
