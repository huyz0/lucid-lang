/**
 * Three implementations of `examples/bank.qed`. Transfers are async (they
 * "talk to a ledger"), so two tellers can interleave between awaits.
 */
import type { Posting } from "./posting";
import { StandardPosting } from "./standard-posting";
import { ReversePosting } from "./reverse-posting";
import { Book } from "./accounts";
import { Tracer } from "../src/index";

// @qedo.package bank
// @qedo.model Bank Bank
// @qedo.default
// @qedo.include accounts.ts
// @qedo.include bank-state.ts
// @qedo.include racy-bank.ts
// @qedo.include bank-math.ts
// @qedo.include bank-ledger.ts
// @qedo.include posting.ts
// @qedo.include standard-posting.ts
// @qedo.include reverse-posting.ts
// @qedo.state alice bob
// @qedo.reset set
// @qedo.observe balances
// @qedo.action Teller.transfer transfer
// @qedo.enabled alice >= 10
// @qedo.ensures alice == old(alice) - 10
// @qedo.ensures bob == old(bob) + 10
// @qedo.done alice < 10
// @qedo.invariant "money is conserved": alice + bob == 30
// @qedo.possible "Bob can get everything": bob == 30
export interface Bank {
  set(alice: number, bob: number): void;
  transfer(teller: number): Promise<boolean>;
  balances(): [number, number];
}

/** Correct: reads and writes in one synchronous section, after the await. */
export class SafeBank implements Bank {
  protected readonly book = new Book();
  openAccount(id: number) { return this.book.openAccount(id); }
  closeAccount(id: number) { return this.book.closeAccount(id); }
  constructor(private readonly tracer: Tracer) {}
  set(alice: number, bob: number) {
    [this.book.accounts.get(1)!.balance, this.book.accounts.get(2)!.balance] = [alice, bob];
  }
  async transfer(teller: number) {
    // @qedo.yield this.tracer teller
    await this.tracer.checkpoint(teller); // qedo:generated
    if (this.book.accounts.get(1)!.balance < 10) return false;
    const writer: Posting = teller === 1 ? new StandardPosting() : new ReversePosting();
    // Read the teller's account first, then orient the transfer Alice to Bob.
    const first = this.book.accounts.get(teller)!;
    const second = this.book.accounts.get(3 - teller)!;
    let source = first;
    let destination = second;
    if (teller === 2) {
      source = destination;
      destination = first;
    }
    writer.post(source, destination, this.book.accounts.get(1)!.balance, this.book.accounts.get(2)!.balance);
    const afterAlice = this.book.accounts.get(1)!.balance;
    const afterBob = this.book.accounts.get(2)!.balance;
    // @qedo.commit Teller.transfer this.tracer teller alice=afterAlice bob=afterBob
    this.tracer.step("transfer").actor("Teller", teller).set("alice", afterAlice).set("bob", afterBob).emit(); // qedo:generated
    return true;
  }
  balances(): [number, number] {
    return [this.book.accounts.get(1)!.balance, this.book.accounts.get(2)!.balance];
  }
  balanceOf(id: number) { return this.book.accounts.get(id)?.balance; }

  async transferBetween(teller: number, from: number, to: number, amount: number) {
    const oldSource = this.book.accounts.get(from);
    const oldTarget = this.book.accounts.get(to);
    await this.tracer.checkpoint(teller);
    const source = this.book.accounts.get(from);
    const target = this.book.accounts.get(to);
    if (!source || !target) return false;
    if (oldSource !== source) return false;
    if (oldTarget !== target) return false;
    if (!Number.isSafeInteger(amount) || from === to || amount <= 0 || source.balance < amount || target.balance > 2147483647 - amount) return false;
    source.balance -= amount;
    target.balance += amount;
    return true;
  }

}

/** Buggy: refuses to empty Alice's account (`>` where the design says `>=`). */
export class StrictBank extends SafeBank {
  override async transfer(teller: number) {
    return this.balances()[0] > 10 && super.transfer(teller);
  }
}

// @qedo.model BankLimit
// @qedo.var remaining: 0..2 = 2
// @qedo.action spend
// @qedo.enabled remaining > 0
// @qedo.ensures remaining == old(remaining) - 1
// @qedo.done remaining == 0
// @qedo.possible "limit reached": remaining == 0

// @qedo.model Inventory
// @qedo.include bank-state.ts
// @qedo.action ship
// @qedo.enabled stock > 0
// @qedo.ensures stock == old(stock) - 1
// @qedo.done stock == 0
// @qedo.possible "sold out": stock == 0
