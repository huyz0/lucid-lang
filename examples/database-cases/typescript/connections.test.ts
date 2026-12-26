import { once } from "node:events";
import { Pool, type PoolClient } from "pg";
import { expect, it } from "vitest";
import { startDatabase } from "./database";

class Shop {
  pool: Pool;

  constructor(pool: Pool) {
    this.pool = pool;
  }

  /** Reads an order, and writes a line into the history. */
  async show(order: number): Promise<string> {
    const connection = await this.pool.connect();
    try {
      const found = await connection.query("SELECT thing FROM orders WHERE id = $1", [order]);
      await this.remember(connection, `Somebody looked at order ${order}`);
      return found.rows[0].thing;
    } finally {
      connection.release();
    }
  }

  async remember(connection: PoolClient, line: string) {
    await connection.query("INSERT INTO history (line) VALUES ($1)", [line]);
  }
}

it("needs only one connection", async () => {
  const database = await startDatabase();
  // One connection. Whoever waits 2 seconds for it gets an error.
  const pool = new Pool({ ...database.login, max: 1, connectionTimeoutMillis: 2000 });
  pool.on("error", () => {}); // If the test fails, the database stops first.
  try {
    await pool.query("CREATE TABLE orders (id bigint PRIMARY KEY, thing text)");
    await pool.query("CREATE TABLE history (line text)");
    await pool.query("INSERT INTO orders VALUES (1, 'robot')");

    expect(await new Shop(pool).show(1)).toBe("robot");
    expect(pool.idleCount, "connections that were given back").toBe(1);
    expect((await pool.query("SELECT line FROM history")).rowCount).toBe(1);

    const closed = once(pool, "remove");
    await pool.end();
    await closed;
  } finally {
    await database.stop();
  }
}, 60_000);
