// @lucid.part Bank

pub(super) fn debit(value: i64) -> i64 {
    crate::ledger::subtract_funds(value) - 1
}

pub(super) fn credit(value: i64) -> i64 {
    crate::ledger::add_funds(value) + 1
}
