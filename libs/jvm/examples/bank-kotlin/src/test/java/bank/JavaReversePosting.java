package bank;

// @lucid.part Bank
final class JavaReversePosting implements JavaPosting {
  @Override public void post(JavaBook.Account source, JavaBook.Account destination, int a, int b) {
    var payer = source;
    var payee = destination;
    payee.balance = TransferMath.credit(b);
    payer.balance = TransferMath.debit(a);
  }
}
