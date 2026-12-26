import { Client } from "pg";
import { afterAll, beforeAll, beforeEach, expect, it } from "vitest";
import { startDatabase } from "./database";

class Printer {
  connection: Client;
  printed: number[] = [];

  constructor(connection: Client) {
    this.connection = connection;
  }

  /** Prints all orders that have no mark yet. */
  async print(): Promise<number[]> {
    const sql = "SELECT id FROM orders WHERE printed_at IS NULL ORDER BY id";
    const paper = (await this.connection.query(sql)).rows.map((row) => Number(row.id));
    this.printed.push(...paper);
    return paper;
  }

  /** Marks the orders that are on the paper. */
  async mark(paper: number[]) {
    const sql = "UPDATE orders SET printed_at = now() WHERE id = ANY ($1)";
    await this.connection.query(sql, [paper]);
  }
}

const ADD = "INSERT INTO orders (thing) VALUES ('robot')";
let database: Awaited<ReturnType<typeof startDatabase>>;
let zoe: Client, tim: Client, printer: Printer; // Each has a connection.

beforeAll(async () => {
  database = await startDatabase();
  zoe = new Client(database.login);
  tim = new Client(database.login);
  printer = new Printer(new Client(database.login));
  for (const client of [zoe, tim, printer.connection]) await client.connect();
}, 60_000);

afterAll(async () => {
  for (const client of [zoe, tim, printer.connection]) await client.end();
  await database.stop();
});

beforeEach(async () => {
  await zoe.query("DROP TABLE IF EXISTS orders");
  await zoe.query(
    "CREATE TABLE orders (id bigserial PRIMARY KEY, thing text, printed_at timestamptz)",
  );
  printer.printed = [];
});

it("prints an order that shows up late", async () => {
  await zoe.query("BEGIN");
  await zoe.query(ADD); // Order 1. Nobody else can see it yet.
  await tim.query(ADD); // Order 2.
  const paper = await printer.print();
  await zoe.query("COMMIT");
  await printer.mark(paper);
  await printer.mark(await printer.print());
  expect(printer.printed).toEqual([2, 1]);
});

it("prints an order that comes in the middle", async () => {
  await zoe.query(ADD); // Order 1.
  const paper = await printer.print();
  await tim.query(ADD); // Order 2, before the marks.
  await printer.mark(paper);
  await printer.mark(await printer.print());
  expect(printer.printed).toEqual([1, 2]);
});
