use postgresql_embedded::{blocking::PostgreSQL, Settings, VersionReq};
use std::time::Duration;

/// A PostgreSQL of its own, with nothing in it. It stops when it is dropped.
/// The first time, it downloads the program.
pub struct Database(PostgreSQL);

impl Database {
    pub fn start() -> Database {
        let mut server = PostgreSQL::new(Settings {
            releases_url: "https://github.com/zonkyio/embedded-postgres-binaries".into(),
            version: VersionReq::parse("=18.3.0").unwrap(),
            timeout: Some(Duration::from_secs(60)),
            ..Settings::default()
        });
        server.setup().unwrap();
        server.start().unwrap();
        Database(server)
    }

    pub fn address(&self) -> String {
        self.0.settings().url("postgres")
    }
}
