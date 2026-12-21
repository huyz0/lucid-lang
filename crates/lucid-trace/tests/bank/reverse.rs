// @lucid.part Bank
pub(super) struct ReversePosting;

impl crate::posting::Posting for ReversePosting {
    fn post(
        &self,
        source: &crate::accounts::Account,
        destination: &crate::accounts::Account,
        a: i64,
        b: i64,
    ) {
        let payer = source;
        let payee = destination;
        payee.balance.set(crate::math::credit(b));
        payer.balance.set(crate::math::debit(a));
    }
}
