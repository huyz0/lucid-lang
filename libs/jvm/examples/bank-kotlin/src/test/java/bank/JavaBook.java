package bank;

import java.util.HashMap;
import java.util.Map;

// @lucid.part Bank
final class JavaBook {
  static final class Account {
    int balance;
    Account(int value) { balance = value; }
  }

  final Map<Integer, Account> accounts = new HashMap<>(Map.of(
      1, new Account(BankState.INITIAL_ALICE),
      2, new Account(0)));

  boolean openAccount(int id) {
    if (id <= 2 || accounts.containsKey(id)) return false;
    accounts.put(id, new Account(0));
    return true;
  }

  boolean closeAccount(int id) {
    if (id <= 2 || !accounts.containsKey(id)) return false;
    if (accounts.get(id).balance != 0) return false;
    accounts.remove(id);
    return true;
  }
}
