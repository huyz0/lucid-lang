// @lucid.part Bank
pub(super) struct StandardPosting;

impl crate::posting::Posting for StandardPosting {
    fn post(
        &self,
        source: &crate::accounts::Account,
        destination: &crate::accounts::Account,
        a: i64,
        b: i64,
    ) {
        let payer = source;
        let payee = destination;
        payer.balance.set(crate::math::debit(a));
        payee.balance.set(crate::math::credit(b));
    }
}
