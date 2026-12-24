// examples/stand.qed in Java: methods that say in different ways that they refused.
package stand;

// @qedo.model Lemonade_stand Booth
// @qedo.state cups
// @qedo.reset reset
// @qedo.observe observe
// @qedo.action pour pour
// @qedo.action sell sell
// @qedo.action give give
// @qedo.action spill spill
class Booth {
  private int cups;

  void reset(int cups) {
    this.cups = cups;
  }

  int[] observe() {
    return new int[] {cups};
  }

  /** There is no room for more cups. */
  static class Full extends Exception {}

  void pour(int n) throws Full {
    if (cups + n > 3) {
      throw new Full();
    }
    cups += n;
  }

  /** The price of a cup. */
  Integer sell() {
    if (cups == 0) {
      throw new IllegalStateException("sold out");
    }
    cups--;
    return 25;
  }

  /** Whether there were enough cups. */
  boolean give(int n) {
    if (n > cups) {
      return false;
    }
    cups -= n;
    return true;
  }

  void spill() {
    cups = 0;
  }

  /** Buggy: a mistake in the code is not a refusal. */
  static class Broken extends Booth {
    @Override
    Integer sell() {
      return observe()[0] == 0 ? (int) "".charAt(0) : super.sell();
    }
  }

  /** Buggy: null does not say why there is no price. */
  static class Mute extends Booth {
    @Override
    Integer sell() {
      return observe()[0] == 0 ? null : super.sell();
    }
  }
}
