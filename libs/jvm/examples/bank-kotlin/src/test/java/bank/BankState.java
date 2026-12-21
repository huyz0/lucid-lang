package bank;

// @lucid.part Bank
// @lucid.var alice: 0..30 = 30
// @lucid.var bob: 0..30 = 0
// @lucid.actor Teller count 2
final class BankState {
  static final int INITIAL_ALICE = 30;
  private BankState() {}
}

// @lucid.part Inventory
// @lucid.var stock: 0..3 = 3

// @lucid.model Door
// @lucid.var opened: bool = false
// @lucid.action toggle
// @lucid.enabled true
// @lucid.ensures opened == not old(opened)
// @lucid.possible "door opens": opened
