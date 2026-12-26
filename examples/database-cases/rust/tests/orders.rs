mod database;

use database::Database;
use postgres::{Client, Error, NoTls};

struct Printer {
    conn: Client,
    printed: Vec<i64>,
}

impl Printer {
    /// Prints all orders that have no mark yet.
    fn print(&mut self) -> Result<Vec<i64>, Error> {
        let sql = "SELECT id FROM orders WHERE printed_at IS NULL ORDER BY id";
        let paper: Vec<i64> = self.conn.query(sql, &[])?.iter().map(|row| row.get("id")).collect();
        self.printed.extend(&paper);
        Ok(paper)
    }

    /// Marks the orders that are on the paper.
    fn mark(&mut self, paper: &[i64]) -> Result<(), Error> {
        let sql = "UPDATE orders SET printed_at = now() WHERE id = ANY ($1)";
        self.conn.execute(sql, &[&paper])?;
        Ok(())
    }
}

const ADD: &str = "INSERT INTO orders (thing) VALUES ('robot')";

/// Zoe, Tim and the printer have a connection each.
fn people(database: &Database) -> Result<(Client, Client, Printer), Error> {
    let connect = || Client::connect(&database.address(), NoTls);
    let mut zoe = connect()?;
    zoe.batch_execute(
        "CREATE TABLE orders (id bigserial PRIMARY KEY, thing text, printed_at timestamptz)",
    )?;
    Ok((zoe, connect()?, Printer { conn: connect()?, printed: vec![] }))
}

#[test]
fn shows_up_late() -> Result<(), Error> {
    let database = Database::start();
    let (mut zoe, mut tim, mut printer) = people(&database)?;
    zoe.batch_execute("BEGIN")?;
    zoe.batch_execute(ADD)?; // Order 1. Nobody else can see it yet.
    tim.batch_execute(ADD)?; // Order 2.
    let paper = printer.print()?;
    zoe.batch_execute("COMMIT")?;
    printer.mark(&paper)?;
    let paper = printer.print()?;
    printer.mark(&paper)?;
    assert_eq!(printer.printed, [2, 1], "printed");
    Ok(())
}

#[test]
fn in_the_middle() -> Result<(), Error> {
    let database = Database::start();
    let (mut zoe, mut tim, mut printer) = people(&database)?;
    zoe.batch_execute(ADD)?; // Order 1.
    let paper = printer.print()?;
    tim.batch_execute(ADD)?; // Order 2, before the marks.
    printer.mark(&paper)?;
    let paper = printer.print()?;
    printer.mark(&paper)?;
    assert_eq!(printer.printed, [1, 2], "printed");
    Ok(())
}
