package bank;

// @lucid.part Bank
final class JavaStandardPosting implements JavaPosting {
  @Override public void post(JavaBook.Account source, JavaBook.Account destination, int a, int b) {
    var payer = source;
    var payee = destination;
    payer.balance = TransferMath.debit(a);
    payee.balance = TransferMath.credit(b);
  }
}
