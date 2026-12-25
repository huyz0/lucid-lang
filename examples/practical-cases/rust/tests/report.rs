use qedo_trace::explore::{explore, Options, System};
use qedo_trace::{Event, Tracer};
use serde_json::json;
use std::sync::Mutex;

/// The lock, and the report with the turn that wrote it.
struct Tables {
    turn: i64,
    free: bool,
    report: i64,
}

struct Database {
    tables: Mutex<Tables>, // Makes each step one step, like a transaction.
    diary: Tracer,
}

impl Database {
    /// What one server does: it takes its turn, and writes the report.
    fn work(&self, server: u32) -> usize {
        self.diary.checkpoint(server); // The others may come in here.
        let Some(mine) = self.take_lock(server) else {
            return 0;
        };
        self.diary.checkpoint(server); // And here, while the server is slow.
        self.write(server, mine);
        2
    }

    fn take_lock(&self, server: u32) -> Option<i64> {
        let mut tables = self.tables.lock().unwrap();
        if !tables.free {
            return None;
        }
        tables.free = false;
        tables.turn += 1;
        log(self.diary.step("take_lock").actor("Server", server), &tables);
        Some(tables.turn)
    }

    fn write(&self, server: u32, mine: i64) {
        let mut tables = self.tables.lock().unwrap();
        if mine >= tables.report {
            tables.report = mine;
        }
        if mine == tables.turn {
            tables.free = true;
        }
        log(self.diary.step("write").actor("Server", server), &tables);
    }

    fn time_is_up(&self) -> bool {
        self.diary.checkpoint(3);
        let mut tables = self.tables.lock().unwrap();
        if tables.free {
            return false;
        }
        tables.free = true;
        log(self.diary.step("time_is_up"), &tables);
        true
    }
}

fn log(entry: Event, tables: &Tables) {
    let entry = entry.state("turn", tables.turn).state("free", tables.free);
    entry.state("report", tables.report).emit();
}

#[test]
fn day_report() {
    let new_database = |diary| {
        let tables = Mutex::new(Tables { turn: 0, free: true, report: 0 });
        let state = |database: &Database| {
            let tables = database.tables.lock().unwrap();
            json!({"turn": tables.turn, "free": tables.free, "report": tables.report})
        };
        System::new(Database { tables, diary }, state)
            .call("Server 1", |database| database.work(1))
            .call("Server 2", |database| database.work(2))
            .call("Clock", |database| database.time_is_up())
    };
    explore("day-report.qed", new_database, &Options::default());
}
