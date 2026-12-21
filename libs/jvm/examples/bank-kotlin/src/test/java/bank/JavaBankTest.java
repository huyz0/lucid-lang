package bank;

import io.github.huyz0.lucid.*;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.stream.Stream;
import org.junit.jupiter.api.*;
import static org.junit.jupiter.api.Assertions.assertTrue;

// @lucid.package bank
// @lucid.model Bank Bank
// @lucid.default
// @lucid.include JavaBook.java
// @lucid.include BankState.java
// @lucid.include RacyJavaBank.java
// @lucid.include TransferMath.java
// @lucid.include JavaLedger.java
// @lucid.include JavaPosting.java
// @lucid.include JavaStandardPosting.java
// @lucid.include JavaReversePosting.java
// @lucid.state alice bob
// @lucid.reset set
// @lucid.observe balances getFirst getSecond
// @lucid.action Teller.transfer transfer
// @lucid.enabled alice >= 10
// @lucid.ensures alice == old(alice) - 10
// @lucid.ensures bob == old(bob) + 10
// @lucid.done alice < 10
// @lucid.invariant "money is conserved": alice + bob == 30
// @lucid.possible "Bob can get everything": bob == 30
class JavaBankTest {
  @Test void accountLifecycle() {
    var bank = new JavaBank();
    assertTrue(!bank.closeAccount(2) && !bank.openAccount(-1));
    assertTrue(bank.openAccount(17) && bank.openAccount(42) && bank.transfer(2));
    var old = bank.book.accounts.get(17);
    old.balance = 5;
    assertTrue(!bank.closeAccount(17) && !bank.openAccount(17));
    assertTrue(bank.book.accounts.get(17) == old);
    old.balance = 0;
    assertTrue(bank.closeAccount(17) && !bank.book.accounts.containsKey(17));
    assertTrue(!bank.closeAccount(17) && bank.openAccount(17));
    old.balance = 99;
    assertTrue(bank.book.accounts.get(17).balance == 0);
    assertTrue(bank.closeAccount(42) && bank.transfer(1));
    Assertions.assertEquals(new kotlin.Pair<>(10, 20), bank.balances());
  }

  // Exercise javac against the same interface and model as the Kotlin bank.
  static class JavaBank implements Bank {
    final Tracer tracer;
    JavaBank() { this(new Tracer(e -> {})); }
    JavaBank(Tracer tracer) { this.tracer = tracer; }
    protected final JavaBook book = new JavaBook();

    public synchronized boolean openAccount(int id) { return book.openAccount(id); }
    public synchronized boolean closeAccount(int id) { return book.closeAccount(id); }

    public synchronized void set(int a, int b) {
      book.accounts.get(1).balance = a;
      book.accounts.get(2).balance = b;
    }

    public synchronized kotlin.Pair<Integer, Integer> balances() {
      return new kotlin.Pair<>(book.accounts.get(1).balance, book.accounts.get(2).balance);
    }

    public boolean transfer(int teller) {
      // @lucid.yield tracer teller
      tracer.checkpoint(teller); // lucid:generated
      synchronized (this) {
        if (book.accounts.get(1).balance < 10) return false;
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
        writer.post(source, destination, book.accounts.get(1).balance, book.accounts.get(2).balance);
        var afterAlice = book.accounts.get(1).balance;
        var afterBob = book.accounts.get(2).balance;
        // @lucid.commit Teller.transfer tracer teller alice=afterAlice bob=afterBob
        tracer.step("transfer").actor("Teller", teller).set("alice", afterAlice).set("bob", afterBob).emit(); // lucid:generated
        return true;
      }
    }
    public synchronized Integer balanceOf(int id) {
      var account = book.accounts.get(id);
      return account == null ? null : account.balance;
    }

    public boolean transferBetween(int teller, int from, int to, int amount) {
      JavaBook.Account oldSource;
      JavaBook.Account oldTarget;
      synchronized (this) {
        oldSource = book.accounts.get(from);
        oldTarget = book.accounts.get(to);
      }
      tracer.checkpoint(teller);
      synchronized (this) {
        var source = book.accounts.get(from);
        var target = book.accounts.get(to);
        if (source == null || target == null) return false;
        if (oldSource != source) return false;
        if (oldTarget != target) return false;
        if (from == to || amount <= 0 || source.balance < amount || target.balance > 2147483647 - amount) return false;
        source.balance -= amount;
        target.balance += amount;
        return true;
      }
    }

  }

  static final class StrictJavaBank extends JavaBank {
    @Override public boolean transfer(int teller) {
      return balances().getFirst() > 10 && super.transfer(teller);
    }
  }

  private static String lucid() {
    String cli = System.getenv("LUCID");
    Assumptions.assumeTrue(cli != null && !cli.isBlank());
    return cli;
  }

  private TestFile cases() throws IOException, InterruptedException {
    Process p = new ProcessBuilder(lucid(), "tests", "--negative", "src/test/java/bank/JavaBankTest.java")
        .redirectError(ProcessBuilder.Redirect.INHERIT).start();
    String json = new String(p.getInputStream().readAllBytes(), StandardCharsets.UTF_8);
    Assertions.assertEquals(0, p.waitFor());
    return TestFile.parse(json);
  }

  private static String replay(String plan, boolean buggy) {
    return Schedule.replay(plan, tracer -> {
      Bank bank = buggy ? new RacyJavaBank(tracer) : new JavaBank(tracer);
      return bank::transfer;
    });
  }

  @Test
  void exploreAndReplay(@org.junit.jupiter.api.io.TempDir Path dir) throws Exception {
    String src = "src/test/java/bank/JavaBankTest.java";
    var generator = new ProcessBuilder(lucid(), "schedules", src, "--action", "Teller.transfer").start();
    var plans = new String(generator.getInputStream().readAllBytes(), StandardCharsets.UTF_8).lines().toList();
    Assertions.assertEquals(0, generator.waitFor());
    Assertions.assertEquals(6, plans.size());
    var failures = new java.util.LinkedHashMap<String, String>();
    for (String plan : plans) {
      for (boolean buggy : new boolean[]{false, true}) {
        var log = replay(plan, buggy);
        var file = Files.writeString(dir.resolve("bank.log"), log);
        Process p = new ProcessBuilder(lucid(), "verify", src, file.toString()).redirectErrorStream(true).start();
        String out = new String(p.getInputStream().readAllBytes(), StandardCharsets.UTF_8);
        int code = p.waitFor();
        if (code == 0) {
          assertTrue(out.contains("conforms (2 events)"), out);
        } else {
          Assertions.assertEquals(1, code, out);
          assertTrue(buggy && out.contains("the model has alice = 10, the log has 20"), out);
          failures.put(plan, log);
        }
      }
    }
    Assertions.assertEquals(4, failures.size());
    var first = failures.entrySet().iterator().next();
    Assertions.assertEquals(first.getValue(), replay(first.getKey(), true));
    String reports = System.getenv("LUCID_REPLAY_DIR");
    if (reports != null) {
      Files.writeString(Path.of(reports, "java.log"), first.getValue(), java.nio.file.StandardOpenOption.CREATE_NEW);
    }
  }

  @TestFactory
  Stream<DynamicTest> locked() throws Exception {
    return LucidTests.dynamicTests(cases(), () -> new JavaBankBinding(new JavaBank()));
  }

  @Test
  void detectsBadGuards() throws Exception {
    var file = cases();
    var strict = Runner.run(file, () -> new JavaBankBinding(new StrictJavaBank()));
    assertTrue(strict.summary().contains("refused enabled action"), strict.summary());
    var loose = Runner.run(file, () -> new JavaBankBinding(new JavaBank() {
      @Override public boolean transfer(int teller) {
        super.transfer(teller);
        return true;
      }
    }));
    assertTrue(loose.summary().contains("accepted disabled action"), loose.summary());
  }

  @Test void dynamicTransfers() {
    var b = new JavaBank();
    assertTrue(b.openAccount(17) && b.openAccount(42));
    assertTrue(b.transferBetween(1, 1, 17, 20) && b.transferBetween(2, 17, 42, 7));
    assertTrue(!b.transferBetween(1, 17, 17, 1) && !b.transferBetween(1, 17, 42, 14));
    assertTrue(!b.transferBetween(1, 17, 42, -1) && !b.transferBetween(1, 17, 99, 1));
    assertTrue(!b.closeAccount(17) && b.balanceOf(17) == 13 && b.balanceOf(42) == 7);
    assertTrue(b.transferBetween(1, 17, 42, 13) && b.closeAccount(17) && b.balanceOf(17) == null);
  }

  @Test void mutateMapDuringTransfer() {
    for (var change : java.util.List.of("replace", "remove", "insert", "other", "spend")) {
      Schedule.replay(change.equals("spend") ? "1,2,1,2" : "1,2,1", tracer -> {
        var b = new JavaBank(tracer);
        if (!change.equals("insert")) b.openAccount(42);
        return id -> {
          if (id == 2) {
            switch (change) {
              case "replace": return b.closeAccount(42) && b.openAccount(42);
              case "remove": return b.closeAccount(42);
              case "insert": return b.openAccount(42);
              case "other": return b.openAccount(99);
              default: return !b.transferBetween(2, 1, 42, 20) && b.balanceOf(1) == 10 && b.balanceOf(42) == 20;
            }
          }
          boolean ok = change.equals("other") || change.equals("spend");
          return b.transferBetween(1, 1, 42, 20) == ok && b.balanceOf(1) == (ok ? 10 : 30)
              && (change.equals("remove") ? b.balanceOf(42) == null : b.balanceOf(42) == (ok ? 20 : 0));
        };
      });
    }
  }
}

// @lucid.model BankLimit
// @lucid.var remaining: 0..2 = 2
// @lucid.action spend
// @lucid.enabled remaining > 0
// @lucid.ensures remaining == old(remaining) - 1
// @lucid.done remaining == 0
// @lucid.possible "limit reached": remaining == 0

// @lucid.model Inventory
// @lucid.include BankState.java
// @lucid.action ship
// @lucid.enabled stock > 0
// @lucid.ensures stock == old(stock) - 1
// @lucid.done stock == 0
// @lucid.possible "sold out": stock == 0
