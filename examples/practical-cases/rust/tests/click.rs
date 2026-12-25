use qedo_trace::explore::{explore, Options, System};
use qedo_trace::Tracer;
use serde_json::json;
use std::sync::Mutex;

struct Account {
    paid: bool,
    charged: i64,
}

struct Bank {
    account: Mutex<Account>,
    diary: Tracer,
}

impl Bank {
    /// Takes the money for the robot, but only once.
    fn pay(&self, click: u32) -> bool {
        self.diary.checkpoint(click); // Another click may come in here.
        let mut account = self.account.lock().unwrap();
        let seen = account.paid;
        if !seen {
            account.paid = true;
            account.charged += 1;
        }
        let step = self.diary.step("pay").actor("Click", click);
        step.state("paid", account.paid).state("charged", account.charged).emit();
        true
    }
}

#[test]
fn double_click() {
    let new_bank = |diary| {
        let account = Mutex::new(Account { paid: false, charged: 0 });
        let state = |bank: &Bank| {
            let account = bank.account.lock().unwrap();
            json!({"paid": account.paid, "charged": account.charged})
        };
        System::new(Bank { account, diary }, state)
            .call("Click 1", |bank| bank.pay(1))
            .call("Click 2", |bank| bank.pay(2))
    };
    explore("double-click.qed", new_bank, &Options::default());
}
