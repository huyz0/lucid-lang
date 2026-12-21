// @lucid.part Bank
use std::cell::Cell;
use std::collections::HashMap;
use std::sync::Arc;

pub(super) struct Account {
    pub(super) balance: Cell<i64>,
    pub(super) token: Arc<()>,
}

pub(super) struct Book {
    pub(super) accounts: HashMap<u32, Account>,
}

impl Book {
    pub(super) fn new() -> Self {
        Self {
            accounts: HashMap::from([
                (
                    1,
                    Account {
                        token: Arc::new(()),
                        balance: Cell::new(super::state::INITIAL_ALICE),
                    },
                ),
                (
                    2,
                    Account {
                        token: Arc::new(()),
                        balance: Cell::new(0),
                    },
                ),
            ]),
        }
    }

    pub(super) fn open_account(&mut self, id: u32) -> bool {
        if id <= 2 || self.accounts.contains_key(&id) {
            return false;
        }
        self.accounts.insert(
            id,
            Account {
                token: Arc::new(()),
                balance: Cell::new(0),
            },
        );
        true
    }

    pub(super) fn close_account(&mut self, id: u32) -> bool {
        if id <= 2 || !self.accounts.contains_key(&id) {
            return false;
        }
        if self.accounts[&id].balance.get() != 0 {
            return false;
        }
        self.accounts.remove(&id);
        true
    }
}
