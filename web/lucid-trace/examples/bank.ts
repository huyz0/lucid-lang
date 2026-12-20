/**
 * Three implementations of `examples/bank.lucid`. Transfers are async (they
 * "talk to a ledger"), so two tellers can interleave between awaits.
 */
import { Tracer } from "../src/index";

export interface Bank {
  set(alice: number, bob: number): void;
  transfer(teller: number): Promise<boolean>;
  balances(): [number, number];
}

const ledger = () => new Promise((resolve) => setTimeout(resolve, 5));

/** Correct: reads and writes in one synchronous section, after the await. */
export class SafeBank implements Bank {
  private alice = 30;
  private bob = 0;
  constructor(private readonly tracer: Tracer) {}
  set(alice: number, bob: number) {
    [this.alice, this.bob] = [alice, bob];
  }
  async transfer(teller: number) {
    await ledger();
    if (this.alice < 10) return false;
    this.alice -= 10;
    this.bob += 10;
    this.tracer.step("transfer").actor("Teller", teller).set("alice", this.alice).set("bob", this.bob).emit();
    return true;
  }
  balances(): [number, number] {
    return [this.alice, this.bob];
  }
}

/** Buggy: reads the balances, awaits, then writes what it read minus 10. */
export class RacyBank extends SafeBank {
  private a = 30;
  private b = 0;
  constructor(private readonly t: Tracer) {
    super(t);
  }
  override set(alice: number, bob: number) {
    [this.a, this.b] = [alice, bob];
  }
  override async transfer(teller: number) {
    const [a, b] = [this.a, this.b];
    if (a < 10) return false;
    await ledger();
    [this.a, this.b] = [a - 10, b + 10];
    this.t.step("transfer").actor("Teller", teller).set("alice", this.a).set("bob", this.b).emit();
    return true;
  }
  override balances(): [number, number] {
    return [this.a, this.b];
  }
}

/** Buggy: refuses to empty Alice's account (`>` where the design says `>=`). */
export class StrictBank extends SafeBank {
  override async transfer(teller: number) {
    return this.balances()[0] > 10 && super.transfer(teller);
  }
}
