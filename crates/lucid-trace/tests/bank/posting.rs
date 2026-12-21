// @lucid.part Bank
pub(super) trait Posting {
    fn post(
        &self,
        source: &crate::accounts::Account,
        destination: &crate::accounts::Account,
        a: i64,
        b: i64,
    );
}
