mod database;

use database::Database;
use postgres::{Client, NoTls};
use r2d2_postgres::{r2d2, PostgresConnectionManager};
use std::error::Error;
use std::time::Duration;

type Pool = r2d2::Pool<PostgresConnectionManager<NoTls>>;

struct Shop {
    pool: Pool,
}

impl Shop {
    /// Reads an order, and writes a line into the history.
    fn show(&self, order: i64) -> Result<String, Box<dyn Error>> {
        let mut conn = self.pool.get()?;
        let found = conn.query_one("SELECT thing FROM orders WHERE id = $1", &[&order])?;
        self.remember(&mut conn, &format!("Somebody looked at order {order}"))?;
        Ok(found.get("thing"))
    }

    fn remember(&self, conn: &mut Client, line: &str) -> Result<(), Box<dyn Error>> {
        conn.execute("INSERT INTO history (line) VALUES ($1)", &[&line])?;
        Ok(())
    }
}

#[test]
fn one_connection() {
    let database = Database::start();
    let login = PostgresConnectionManager::new(database.address().parse().unwrap(), NoTls);
    let pool = Pool::builder()
        .max_size(1)
        .connection_timeout(Duration::from_secs(2)) // Whoever waits longer gets an error.
        .build(login)
        .unwrap();
    let setup = "CREATE TABLE orders (id bigint PRIMARY KEY, thing text);
        CREATE TABLE history (line text);
        INSERT INTO orders VALUES (1, 'robot')";
    pool.get().unwrap().batch_execute(setup).unwrap();

    let shop = Shop { pool: pool.clone() };
    let thing = shop.show(1).map_err(|error| error.to_string());
    assert_eq!(thing, Ok("robot".into()));
    let lines = pool.get().unwrap().query("SELECT line FROM history", &[]).unwrap();
    assert_eq!(lines.len(), 1, "lines in the history");
}
