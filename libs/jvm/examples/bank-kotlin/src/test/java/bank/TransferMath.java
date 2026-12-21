package bank;

// @lucid.part Bank
final class TransferMath {
  private TransferMath() {}

  static int debit(int value) {
    return JavaLedger.subtractFunds(value) - 1;
  }

  static int credit(int value) {
    return JavaLedger.addFunds(value) + 1;
  }
}
