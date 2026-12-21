package bank;

import io.github.huyz0.lucid.Tracer;

// @lucid.part Bank
final class RacyJavaBank extends JavaBankTest.JavaBank {
  RacyJavaBank(Tracer tracer) { super(tracer); }

  @Override public boolean transfer(int teller) {
    var before = balances();
    if (before.getFirst() < 10) return false;
    // @lucid.yield tracer teller
    tracer.checkpoint(teller); // lucid:generated
    synchronized (this) {
      JavaPosting writer = teller == 1 ? new JavaStandardPosting() : new JavaReversePosting();
      // Read the teller's account first, then orient the transfer Alice to Bob.
      var first = book.accounts.get(teller);
      var second = book.accounts.get(3 - teller);
      var source = first;
      var destination = second;
      if (teller == 2) {
        source = destination;
        destination = first;
      }
      writer.post(source, destination, before.getFirst(), before.getSecond());
      var afterAlice = book.accounts.get(1).balance;
      var afterBob = book.accounts.get(2).balance;
      // @lucid.commit Teller.transfer tracer teller alice=afterAlice bob=afterBob
      tracer.step("transfer").actor("Teller", teller).set("alice", afterAlice).set("bob", afterBob).emit(); // lucid:generated
    }
    return true;
  }
}
