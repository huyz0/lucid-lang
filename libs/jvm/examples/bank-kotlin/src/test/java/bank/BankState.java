package bank;

// @qedo.part Bank
// @qedo.var alice: 0..30 = 30
// @qedo.var bob: 0..30 = 0
// @qedo.actor Teller count 2
final class BankState {
  static final int INITIAL_ALICE = 30;
  private BankState() {}
}

// @qedo.part Inventory
// @qedo.var stock: 0..3 = 3

// @qedo.model Door
// @qedo.var opened: bool = false
// @qedo.action toggle
// @qedo.enabled true
// @qedo.ensures opened == not old(opened)
// @qedo.possible "door opens": opened
