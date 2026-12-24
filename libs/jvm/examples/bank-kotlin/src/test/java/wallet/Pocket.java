// examples/wallet.qed in Java: actions with arguments.
package wallet;

// @qedo.package wallet
// @qedo.model Wallet Pocket
// @qedo.state coins unlocked
// @qedo.reset reset
// @qedo.observe observe
// @qedo.action spend spend
// @qedo.action earn earn
// @qedo.action flip flip
interface Pocket {
  void reset(int coins, boolean unlocked);

  Object[] observe();

  boolean spend(long n);

  boolean earn(boolean lucky, int n);

  boolean flip();
}
