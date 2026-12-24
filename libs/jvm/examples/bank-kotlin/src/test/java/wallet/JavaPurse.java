package wallet;

/** Correct. */
class JavaPurse implements Pocket {
  private int coins;
  private boolean unlocked;

  @Override
  public void reset(int coins, boolean unlocked) {
    this.coins = coins;
    this.unlocked = unlocked;
  }

  @Override
  public Object[] observe() {
    return new Object[] {coins, unlocked};
  }

  @Override
  public boolean spend(long n) {
    if (!unlocked || n > coins) {
      return false;
    }
    coins -= n;
    return true;
  }

  @Override
  public boolean earn(boolean lucky, int n) {
    int gain = lucky ? 2 * n : n;
    if (!unlocked || coins + gain > 4) {
      return false;
    }
    coins += gain;
    return true;
  }

  @Override
  public boolean flip() {
    unlocked = !unlocked;
    return true;
  }
}
