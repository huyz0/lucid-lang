use super::{Bank, Mutex, Tracer};

// @lucid.part Bank
/// Buggy: reads, then writes later, so two tellers can both read 30.
pub(super) struct Racy {
    pub(super) b: Mutex<crate::accounts::Book>,
    pub(super) tracer: Tracer,
}

impl Bank for Racy {
    fn set(&self, alice: i64, bob: i64) {
        let b = self.b.lock().unwrap();
        b.accounts[&1].balance.set(alice);
        b.accounts[&2].balance.set(bob);
    }
    fn transfer(&self, teller: u32) -> bool {
        let (alice, bob) = self.balances();
        if alice < 10 {
            return false;
        }
        // @lucid.yield self.tracer teller
        self.tracer.checkpoint(teller); // lucid:generated
        let b = self.b.lock().unwrap();
        let writer: &dyn crate::posting::Posting = if teller == 1 {
            &crate::standard::StandardPosting
        } else {
            &crate::reverse::ReversePosting
        };
        // Read the teller's account first, then orient the transfer Alice to Bob.
        let first = &b.accounts[&teller];
        let second = &b.accounts[&(3 - teller)];
        let mut source = first;
        let mut destination = second;
        if teller == 2 {
            source = destination;
            destination = first;
        }
        writer.post(source, destination, alice, bob);
        let after = (b.accounts[&1].balance.get(), b.accounts[&2].balance.get());
        // @lucid.commit Teller.transfer self.tracer teller alice=after.0 bob=after.1
        self.tracer // lucid:begin
            .step("transfer")
            .actor("Teller", teller)
            .state("alice", after.0)
            .state("bob", after.1)
            .emit(); // lucid:generated
        true
    }
    fn balances(&self) -> (i64, i64) {
        let b = self.b.lock().unwrap();
        (b.accounts[&1].balance.get(), b.accounts[&2].balance.get())
    }
}
