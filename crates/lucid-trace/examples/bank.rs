//! A bank whose transfers follow `examples/bank.lucid`, logging each step
//! through `tracing` as JSON. Check a run against the model with:
//!
//! ```text
//! cargo run -p lucid-trace --example bank > bank.log
//! cargo run -p lucid-checker -- verify examples/bank.lucid bank.log
//! ```

use lucid_trace::{Tracer, TracingSink};
use std::sync::{Arc, Mutex};

/// Alice's and Bob's balances, behind one lock so each transfer is atomic.
pub struct Bank {
    balances: Mutex<(i64, i64)>,
    tracer: Tracer,
}

impl Bank {
    pub fn new(tracer: Tracer) -> Self {
        Bank {
            balances: Mutex::new((30, 0)),
            tracer,
        }
    }

    /// Moves 10 from Alice to Bob if Alice has it. `teller` is 1 or 2.
    pub fn transfer(&self, teller: u32) -> bool {
        let mut b = self.balances.lock().unwrap();
        if b.0 < 10 {
            return false;
        }
        b.0 -= 10;
        b.1 += 10;
        // Logged while the lock is held, so events are in step order.
        // @lucid.commit Teller.transfer self.tracer teller alice=b.0 bob=b.1
        self.tracer // lucid:begin
            .step("transfer")
            .actor("Teller", teller)
            .state("alice", b.0)
            .state("bob", b.1)
            .emit(); // lucid:generated
        true
    }
}

fn main() {
    tracing_subscriber::fmt().json().init();
    let bank = Arc::new(Bank::new(Tracer::new(TracingSink)));
    let tellers: Vec<_> = (1..=2)
        .map(|t| {
            let bank = bank.clone();
            std::thread::spawn(move || while bank.transfer(t) {})
        })
        .collect();
    for t in tellers {
        t.join().unwrap();
    }
}
