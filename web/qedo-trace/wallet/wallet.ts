/** examples/wallet.qed in TypeScript: actions with arguments. */
// @qedo.package wallet
// @qedo.model Wallet Wallet
// @qedo.state coins unlocked
// @qedo.reset reset
// @qedo.observe observe
// @qedo.action spend spend
// @qedo.action earn earn
// @qedo.action flip flip
export interface Wallet {
  reset(coins: number, unlocked: boolean): void;
  observe(): [number, boolean];
  spend(n: bigint): boolean;
  earn(lucky: boolean, n: number): boolean;
  flip(): boolean;
}

/** Correct. */
export class Purse implements Wallet {
  protected coins = 0;
  protected unlocked = false;

  reset(coins: number, unlocked: boolean) {
    this.coins = coins;
    this.unlocked = unlocked;
  }

  observe(): [number, boolean] {
    return [this.coins, this.unlocked];
  }

  spend(n: bigint) {
    if (!this.unlocked || n > this.coins) return false;
    this.coins -= Number(n);
    return true;
  }

  earn(lucky: boolean, n: number) {
    const gain = lucky ? 2 * n : n;
    if (!this.unlocked || this.coins + gain > 4) return false;
    this.coins += gain;
    return true;
  }

  flip() {
    this.unlocked = !this.unlocked;
    return true;
  }
}

/** Buggy: it looks for a single coin, whatever it spends. */
export class Careless extends Purse {
  override spend(n: bigint) {
    if (!this.unlocked || this.coins < 1) return false;
    this.coins = Math.max(0, this.coins - Number(n));
    return true;
  }
}
